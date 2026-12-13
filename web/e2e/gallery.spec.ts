// Covers: src/features/gallery/, src/ui/NameDialog.vue
// The Gallery in Chromium (P4.08a′), against a real server: datasets made, renamed and deleted by
// another page shown as they are, their thumbnails had; a project made, chosen, searched and its
// card opened by keyboard alone, and come back to; the grid moved along as it is laid out; a
// dataset's own address opened afresh; and the tab passing axe in both themes, empty and full.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

type Dataset = components['schemas']['datasets_list_output'][number]

const cards = (page: Page) => page.locator('a[data-dataset]')
const card = (page: Page, name: string) => cards(page).filter({ hasText: name })
const said = (page: Page) => page.locator('.datasets [role="status"]')
const search = (page: Page) => page.getByLabel('Search by name or kind')

/** How many of the cards' thumbnails have been had, and drawn. */
const drawn = (page: Page) =>
  page
    .locator('a[data-dataset] img')
    .evaluateAll((all) => (all as HTMLImageElement[]).filter((i) => i.naturalWidth > 0).length)

/** Captures `frames` frames into `project`, as `name`: the dataset, once it is listed. */
async function captured(api: Api, project: string, name: string, frames = 1) {
  await act(api, '/camera/start_streaming', {})
  const kind =
    frames === 1 ? { kind: 'single' as const } : { kind: 'burst' as const, count: frames }
  await act(api, '/capture/capture', { project, name, kind })
  const until = Date.now() + 60_000
  while (Date.now() < until) {
    const listed = (await act(api, '/datasets/list', { project })) as Dataset[]
    const made = listed.find((one) => one.name === name)
    if (made !== undefined) {
      await act(api, '/camera/stop_streaming', {})
      return made
    }
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
  throw new Error(`${name} wasn't captured in a minute`)
}

test('what another page makes, renames and deletes is on every page’s Gallery', async ({
  page,
  context,
  server,
}) => {
  const api = new Api(server.url)
  const made = await act(api, '/datasets/create_project', { name: 'Liver' })
  const other = await context.newPage()
  for (const one of [page, other]) {
    await one.goto('/#/gallery')
    await expect(said(one)).toHaveText(/^Nothing here yet/)
  }
  const one = await captured(api, 'Liver', 'the first', 3)
  for (const shown of [page, other]) {
    await expect(cards(shown)).toHaveCount(1)
    await expect(card(shown, 'the first')).toContainText('Capture, 3 frames')
    await expect.poll(() => drawn(shown)).toBe(1)
    await expect(shown.locator('[data-project]')).toContainText('One dataset')
  }
  await act(api, '/datasets/rename', { id: one.id, name: 'the second' })
  await expect(card(page, 'the second')).toBeVisible()
  await expect(cards(other)).toHaveText([/the second/])
  // Its project renamed, and its folder with it: the card and its thumbnail as they were.
  await act(api, '/datasets/rename_project', { id: made.id, name: 'Kidney' })
  await expect(page.getByRole('heading', { name: 'Kidney' })).toBeVisible()
  await page.reload()
  await expect(card(page, 'the second')).toBeVisible()
  await expect.poll(() => drawn(page)).toBe(1)
  await act(api, '/datasets/delete', { id: one.id })
  for (const shown of [page, other]) {
    await expect(cards(shown)).toHaveCount(0)
    await expect(said(shown)).toHaveText(/^Nothing here yet/)
  }
})

test('a project is made, chosen and searched, and a card opened and left, by keyboard alone', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  await captured(api, 'Liver', 'a burst', 2)
  await captured(api, 'Liver', 'one')
  await page.goto('/#/gallery')
  await expect(cards(page)).toHaveCount(2)
  const { keyboard } = page
  await page.getByRole('button', { name: 'New project…' }).focus()
  await keyboard.press('Enter')
  await expect(page.getByLabel('Its name')).toBeFocused()
  await keyboard.type('Skin')
  await keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page.getByRole('heading', { name: 'Skin' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'New project…' })).toBeFocused()
  // Back over Skin to Liver.
  await keyboard.press('Shift+Tab')
  await keyboard.press('Shift+Tab')
  await expect(page.getByRole('button', { name: 'Liver' })).toBeFocused()
  await keyboard.press('Enter')
  await expect(cards(page)).toHaveCount(2)
  // On to the search, and past the sort to the one that matches.
  for (let i = 0; i < 3; i++) await keyboard.press('Tab')
  await expect(search(page)).toBeFocused()
  await keyboard.type('burst')
  await expect(said(page)).toHaveText('1 of 2 datasets')
  await keyboard.press('Tab')
  await keyboard.press('Tab')
  await expect(card(page, 'a burst')).toBeFocused()
  await keyboard.press('Enter')
  const opened = page.locator('[data-open]')
  await expect(opened.getByRole('heading', { name: 'a burst' })).toBeVisible()
  await expect(opened).toBeFocused()
  await keyboard.press('Tab')
  await expect(page.getByRole('link', { name: 'Back to Liver' })).toBeFocused()
  await keyboard.press('Enter')
  await expect(card(page, 'a burst')).toBeFocused()
  await expect(search(page)).toHaveValue('burst')
})

test('the arrows move along the cards as they are laid out', async ({ page, server }) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  for (const name of ['1', '2', '3', '4', '5', '6']) await captured(api, 'Liver', `number ${name}`)
  await page.goto('/#/gallery')
  await expect(cards(page)).toHaveCount(6)
  const tops = await cards(page).evaluateAll((all) => all.map((a) => a.getBoundingClientRect().top))
  const columns = tops.filter((top) => top === tops[0]).length
  expect(columns).toBeGreaterThan(1)
  expect(columns).toBeLessThan(6)
  await cards(page).first().focus()
  await page.keyboard.press('ArrowRight')
  await expect(cards(page).nth(1)).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(cards(page).nth(Math.min(1 + columns, 5))).toBeFocused()
  await page.keyboard.press('Home')
  await expect(cards(page).first()).toBeFocused()
  await page.keyboard.press('End')
  await expect(cards(page).last()).toBeFocused()
  // One stop: Tab goes out of the grid, and back to where it was.
  await page.keyboard.press('Shift+Tab')
  await expect(page.getByRole('combobox')).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(cards(page).last()).toBeFocused()
})

test('a dataset’s address opens it afresh, its project chosen', async ({ page, server }) => {
  const api = new Api(server.url)
  for (const name of ['Liver', 'Skin']) await act(api, '/datasets/create_project', { name })
  const { id } = await captured(api, 'Skin', 'a mole')
  await page.goto(`/#/gallery/${id}`)
  await expect(page.locator('[data-open]').getByRole('heading', { name: 'a mole' })).toBeVisible()
  await expect(page.locator('[data-project][aria-current]')).toContainText('Skin')
  await page.getByRole('link', { name: 'Back to Skin' }).click()
  await expect(card(page, 'a mole')).toBeVisible()
  await page.goto('/#/gallery/nothing')
  await expect(page.getByRole('alert')).toContainText("This dataset can't be opened")
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Gallery passes axe in ${scheme}: without a project, full, searched and opened`, async ({
    page,
    server,
  }) => {
    const api = new Api(server.url)
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/#/gallery')
    await expect(page.locator('.projects')).toContainText('None yet.')
    expect(await axeFaults(page)).toEqual([])
    await act(api, '/datasets/create_project', { name: 'Liver' })
    await expect(said(page)).toHaveText(/^Nothing here yet/)
    expect(await axeFaults(page)).toEqual([])
    await captured(api, 'Liver', 'a burst', 2)
    await captured(api, 'Liver', 'one')
    await expect.poll(() => drawn(page)).toBe(2)
    expect(await axeFaults(page)).toEqual([])
    await search(page).fill('nothing like it')
    await expect(said(page)).toContainText('match')
    expect(await axeFaults(page)).toEqual([])
    await search(page).fill('')
    await card(page, 'one').click()
    await expect(page.locator('[data-open] h2')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
