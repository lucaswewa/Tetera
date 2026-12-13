// Covers: src/features/recipes/, src/app/router.ts, src/app/tabs.ts
// The Workspace's recipes in Chromium (P4.09a′), against a real server: every one of Tetera's own
// opened from the library, at its own address, in running order, with nothing marked; one the user
// saved listed with when it changed; a step added from the palette by keyboard alone, moved and
// removed, what is left unfed marked and undone; the recipe come back to; and the tab passing axe
// in both themes, the library alone, a recipe open, and the palette open. And (P4.09a″) crop and
// measure built from nothing, its inputs, steps, versions, parameters and outputs chosen, the
// same as Tetera's own, step for step; and axe again with a step's parameters open, and a choice's
// list open. And (P4.09a‴) every one of Tetera's own saved back unchanged under another name; one
// saved, and the same after a reload; a problem shown at its parameter; and axe with problems
// shown and each dialog open.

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
/** The recipe as the page's JSON has it. */
async function jsonOf(page: Page) {
  const json = page.locator('.recipe-json')
  if (!(await json.evaluate((one) => (one as HTMLDetailsElement).open)))
    await json.locator('summary').click()
  return json.locator('pre').innerText()
}
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
/** A recipe's steps by id, which their order doesn't change. */
const byId = <T extends { nodes: { id: string }[] }>(recipe: T) => ({
  ...recipe,
  nodes: Object.fromEntries(recipe.nodes.map((one) => [one.id, one])),
})
/** Chooses `option` from the chooser `name`. */
async function choose(page: Page, name: string, option: string) {
  await page.getByRole('combobox', { name, exact: true }).click()
  await page.getByRole('option', { name: option, exact: true }).click()
}
/** Gives `part`'s name `name`. */
async function name(page: Page, part: string, name: string) {
  const field = page.locator(`${part} .part-name input`)
  await field.fill(name)
  await field.press('Enter')
}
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
  await expect(page.locator('[data-step="crop"] [data-port="image"] .source')).toHaveAttribute(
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
  await expect(page.locator('[data-step="show"] [data-port="image"] .source')).toHaveAttribute(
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

test("crop and measure built from nothing is the same as Tetera's own", async ({
  page,
  server,
}) => {
  const stock = await act(new Api(server.url), '/pipeline/get_recipe', {
    name: 'crop and measure',
  })
  await page.goto('/#/workspace')
  await button(page, 'New recipe').click()
  await expect(heading(page)).toHaveText('A new recipe')
  const about = page.locator('.about input')
  await about.nth(0).fill('crop and measure')
  await about.nth(0).press('Tab')
  await about.nth(1).fill(stock.summary ?? '')
  await about.nth(1).press('Tab')
  // Its input: a three-channel, 16-bit image.
  await button(page, 'Add an input').click()
  await name(page, '[data-input="input"]', 'frame')
  await choose(page, 'Channels', 'Three, colour')
  await choose(page, 'Samples', '16-bit')
  // Its steps, from the palette: the statistics first, then the crop, moved above it.
  for (const node of ['tetera.statistics', 'tetera.crop']) {
    await button(page, 'Add a step').click()
    await page.locator(`[data-node="${node}"]`).click()
  }
  await name(page, '[data-step="statistics"]', 'measure')
  await button(page, 'Move crop up').click()
  await expect.poll(() => steps(page)).toEqual(['crop', 'measure'])
  // Fed, each from what is of a type it takes, above it.
  await page.getByRole('combobox', { name: 'image of crop' }).click()
  await expect(page.getByRole('option')).toHaveText(['Nothing', 'frame'])
  await page.getByRole('option', { name: 'frame', exact: true }).click()
  await choose(page, 'image of measure', 'crop.image')
  // The crop at version 1, and its rectangle: not an edit until it lacks nothing.
  await page.locator('[data-step="crop"] .version').getByRole('combobox').click()
  await page.getByRole('option', { name: '1', exact: true }).click()
  const crop = page.locator('[data-parameters="crop"]')
  await crop.locator('summary').click()
  for (const [field, value] of [
    ['x', '64'],
    ['y', '64'],
    ['width', '256'],
    ['height', '256'],
  ] as const) {
    await expect(crop.locator('summary code')).toHaveText('{}')
    const input = crop.locator(`[data-field="${field}"] input`)
    await input.fill(value)
    await input.press('Enter')
  }
  await expect(crop.locator('summary code')).toHaveText('{"x":64,"y":64,"width":256,"height":256}')
  // Its outputs, added and chosen.
  for (const [output, from] of [
    ['statistics', 'measure.table'],
    ['cropped', 'crop.image'],
  ] as const) {
    await button(page, 'Add an output').click()
    await name(page, '[data-output="output"]', output)
    await choose(page, `What feeds ${output}`, from)
  }
  await expect(unfed(page)).toHaveCount(0)
  await page.locator('.recipe-json summary').click()
  const built = JSON.parse(await page.locator('.recipe-json pre').innerText()) as typeof stock
  expect(byId(built)).toEqual(byId(stock))
})

test("every one of Tetera's own saves back unchanged, under another name", async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  for (const [name] of STOCK) {
    await page.goto(`/#/workspace/${encodeURIComponent(name)}`)
    await expect(heading(page)).toHaveText(name)
    await expect(page.locator('#recipe-unsavable')).toHaveText(
      "One of Tetera's own has this name: save it as another.",
    )
    await button(page, 'Save as…').click()
    const dialog = page.getByRole('dialog')
    await dialog.getByRole('textbox').fill(`${name}, mine`)
    await dialog.getByRole('button', { name: 'Save', exact: true }).click()
    await expect(heading(page)).toHaveText(`${name}, mine`)
    expect(decodeURIComponent(new URL(page.url()).hash)).toBe(`#/workspace/${name}, mine`)
    const stock = await act(api, '/pipeline/get_recipe', { name })
    const saved = await act(api, '/pipeline/get_recipe', { name: `${name}, mine` })
    expect(byId(saved), name).toEqual(byId({ ...stock, name: `${name}, mine` }))
  }
})

test('a recipe saved is the same after a reload; a problem is shown at its parameter', async ({
  page,
  server,
}) => {
  await page.goto('/#/workspace/crop and measure')
  await expect(heading(page)).toHaveText('crop and measure')
  // A zero width: the server's problem at its field, and Save says why it can't.
  const crop = page.locator('[data-parameters="crop"]')
  await crop.locator('summary').click()
  const width = crop.locator('[data-field="width"] input')
  await width.fill('0')
  await width.press('Enter')
  await expect(crop.locator('[data-field="width"]')).toContainText(
    'a crop is at least 1 × 1, not 0 × 256',
  )
  await expect(crop.locator('summary')).toContainText('a problem')
  await expect(page.locator('#recipe-unsavable')).toHaveText('It has a problem, shown where it is.')
  await expect(button(page, 'Save')).toBeDisabled()
  await expect(button(page, 'Save as…')).toBeDisabled()
  // Mended, renamed and saved: its address follows, and a reload reads the same recipe.
  await width.fill('128')
  await width.press('Enter')
  await expect(crop.locator('[data-field="width"] .error')).toHaveCount(0)
  await page.locator('.about input').first().fill('narrow crop')
  await page.locator('.about input').first().press('Tab')
  await expect(button(page, 'Save')).toBeEnabled()
  await button(page, 'Save').click()
  await expect(page.locator('#recipe-unsavable')).toHaveText(
    'Nothing to save: it is as it was saved.',
  )
  expect(new URL(page.url()).hash).toBe('#/workspace/narrow%20crop')
  const before = JSON.parse(await jsonOf(page)) as unknown
  await page.reload()
  await expect(heading(page)).toHaveText('narrow crop')
  expect(JSON.parse(await jsonOf(page))).toEqual(before)
  const saved = await act(new Api(server.url), '/pipeline/get_recipe', { name: 'narrow crop' })
  expect(byId(saved)).toEqual(byId(before as typeof saved))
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
    // A step's parameters open, the recipe as JSON open; and a choice's list open, alone, as the
    // rest is hidden while it is.
    await page.keyboard.press('Escape')
    await button(page, 'Undo').click()
    await page.locator('[data-parameters="crop"] summary').click()
    await page.locator('.recipe-json summary').click()
    expect(await axeFaults(page)).toEqual([])
    await page.getByRole('combobox', { name: 'image of measure' }).click()
    await expect(page.getByRole('option')).not.toHaveCount(0)
    expect(await axeFaults(page, '[role="listbox"]')).toEqual([])
    // A problem shown at its parameter, and in the steps' summary; then each dialog, alone.
    await page.keyboard.press('Escape')
    const width = page.locator('[data-parameters="crop"] [data-field="width"] input')
    await width.fill('0')
    await width.press('Enter')
    await expect(page.locator('#recipe-unsavable')).toHaveText(/problem/)
    expect(await axeFaults(page)).toEqual([])
    await width.fill('256')
    await width.press('Enter')
    await expect(button(page, 'Save as…')).toBeEnabled()
    await button(page, 'Save as…').click()
    await expect(page.getByRole('dialog')).toBeVisible()
    expect(await axeFaults(page, '[role="dialog"]')).toEqual([])
    await page.getByRole('dialog').getByRole('textbox').fill(`mine, ${scheme}`)
    await page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click()
    await expect(heading(page)).toHaveText(`mine, ${scheme}`)
    await button(page, 'Delete').click()
    await expect(page.getByRole('alertdialog')).toBeVisible()
    expect(await axeFaults(page, '[role="alertdialog"]')).toEqual([])
    await page.getByRole('alertdialog').getByRole('button', { name: 'Cancel' }).click()
    await page.locator('.about input').nth(1).fill('changed')
    await page.locator('.about input').nth(1).press('Tab')
    await library(page).filter({ hasText: 'denoise' }).first().click()
    await expect(page.getByRole('alertdialog')).toBeVisible()
    expect(await axeFaults(page, '[role="alertdialog"]')).toEqual([])
  })
}
