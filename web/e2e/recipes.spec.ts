// Covers: src/features/recipes/, src/app/router.ts, src/app/tabs.ts
// The Workspace's recipes in Chromium (P4.09a′), against a real server: every one of Tetera's own
// opened from the library, at its own address, in running order, with nothing marked; one the user
// saved listed with when it changed; a step added from the palette by keyboard alone, moved and
// removed, what is left unfed marked and undone; the recipe come back to; and the tab passing axe
// in both themes, the library alone, a recipe open, and the palette open.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

/** Tetera's own recipes, as the server lists them, and their steps in running order. */
const STOCK = [
  ['live chain', ['less_dark', 'flat_less_dark', 'even', 'rgb', 'small', 'colour', 'jpeg']],
  ['crop and measure', ['crop', 'measure']],
  ['denoise', ['smooth', 'show']],
  ['denoise and colour', ['less_dark', 'rgb', 'smooth', 'colour']],
  ['raw-to-colour', ['less_dark', 'even', 'rgb', 'colour']],
] as const

const library = (page: Page) => page.locator('a[data-recipe]')
const heading = (page: Page) => page.locator('#recipe-heading')
const steps = (page: Page) =>
  page
    .locator('[data-step]')
    .evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.step))
const unfed = (page: Page) => page.locator('[data-unfed]')
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
/** The step, or input, or output, that has the focus. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const part = document.activeElement?.closest<HTMLElement>('[data-step], [data-node], .palette')
    return (
      part?.dataset.step ??
      part?.dataset.node ??
      (part ? 'palette' : document.activeElement?.tagName)
    )
  })

test("every one of Tetera's own recipes opens from the library, at its own address", async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  const denoise = await act(api, '/pipeline/get_recipe', { name: 'denoise' })
  await act(api, '/pipeline/save_recipe', { recipe: { ...denoise, name: 'mine' } } as never)
  await page.goto('/#/workspace')
  await expect(library(page)).toHaveText([
    ...STOCK.map(([name]) => `${name}Read only`),
    /^mineChanged \d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/,
  ])
  await expect(page.getByText('Open a recipe from the library')).toBeVisible()
  for (const [name, order] of STOCK) {
    await library(page).filter({ hasText: name }).first().click()
    await expect(heading(page)).toHaveText(name)
    expect(new URL(page.url()).hash).toBe(`#/workspace/${encodeURIComponent(name)}`)
    expect(await steps(page), name).toEqual(order)
    await expect(unfed(page), name).toHaveCount(0)
    await expect(page.locator(`a[data-recipe="${name}"]`)).toHaveAttribute('aria-current', 'page')
  }
  // Opened afresh at its address.
  await page.goto('/#/workspace/denoise')
  await expect(heading(page)).toHaveText('denoise')
  await page.goto('/#/workspace/nothing')
  await expect(page.getByRole('alert')).toContainText("nothing couldn't be opened")
})

test('a step is added from the palette by keyboard alone, moved, removed and undone', async ({
  page,
}) => {
  await page.goto('/#/workspace/denoise')
  await expect(heading(page)).toHaveText('denoise')
  await button(page, 'Add a step').focus()
  await page.keyboard.press('Enter')
  await expect(page.getByLabel('Search the nodes')).toBeFocused()
  await page.keyboard.type('crop')
  await page.keyboard.press('ArrowDown')
  expect(await focused(page)).toBe('tetera.crop')
  await page.keyboard.press('Enter')
  await expect.poll(() => steps(page)).toEqual(['smooth', 'show', 'crop'])
  expect(await focused(page)).toBe('crop')
  await expect(page.locator('[data-step="crop"] [data-port="image"]')).toHaveAttribute(
    'data-unfed',
    'nothing',
  )
  // Moved up twice by key, the focus with it.
  await page.keyboard.press('Alt+ArrowUp')
  await page.keyboard.press('Alt+ArrowUp')
  await expect.poll(() => steps(page)).toEqual(['crop', 'smooth', 'show'])
  expect(await focused(page)).toBe('crop')
  // Smooth removed: show's input is marked, as is the output it fed.
  await button(page, 'Remove smooth').click()
  await expect.poll(() => steps(page)).toEqual(['crop', 'show'])
  await expect(page.locator('[data-step="show"] [data-port="image"]')).toHaveAttribute(
    'data-unfed',
    'gone',
  )
  await expect(page.locator('[data-output="smooth"] .source')).toHaveAttribute('data-unfed', 'gone')
  // Undone by key, from the heading: smooth is back, and nothing is marked but the crop.
  await heading(page).focus()
  await page.keyboard.press('Control+z')
  await expect.poll(() => steps(page)).toEqual(['crop', 'smooth', 'show'])
  await expect(unfed(page)).toHaveCount(1)
  // The tab left and come back to: the recipe as it was left.
  await page.getByRole('link', { name: 'Gallery' }).click()
  await page.getByRole('link', { name: 'Workspace' }).click()
  await expect.poll(() => steps(page)).toEqual(['crop', 'smooth', 'show'])
  expect(new URL(page.url()).hash).toBe('#/workspace/denoise')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Workspace passes axe in ${scheme}: the library, a recipe open, and the palette`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/#/workspace')
    await expect(library(page)).toHaveCount(STOCK.length)
    expect(await axeFaults(page)).toEqual([])
    await library(page).filter({ hasText: 'crop and measure' }).click()
    await expect(heading(page)).toHaveText('crop and measure')
    expect(await axeFaults(page)).toEqual([])
    await button(page, 'Remove crop').click()
    await expect(unfed(page)).not.toHaveCount(0)
    expect(await axeFaults(page)).toEqual([])
    await button(page, 'Add a step').click()
    await expect(page.getByLabel('Search the nodes')).toBeFocused()
    expect(await axeFaults(page)).toEqual([])
  })
}
