// Covers: src/features/reports/, src/ui/history.ts, src/ui/TextArea.vue, src/ui/schema/, src/app/router.ts
// The reports' templates in Chromium (P4.10d‴), against a real server: reached from the Workspace;
// Tetera's own listed and opened at their addresses, each block's form drawn from the server's
// schema; one saved as another, a block of each kind added and set, moved and removed, saved, the
// same after a reload, and deleted; one the server refuses saying why; and the page passing axe in
// both themes, the library alone, a template open, a choice's list open, and each dialog.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const DATASET = "A dataset's summary"
const RECOGNITION = "Recognition's summary"

const library = (page: Page) => page.locator('a[data-template]')
const heading = (page: Page) => page.locator('#template-heading')
const kinds = (page: Page) =>
  page
    .locator('[data-block]')
    .evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.kind))
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const block = (page: Page, at: number) => page.locator(`[data-block="${at}"]`)
/** Chooses `option` from the chooser `name`. */
async function choose(page: Page, name: string, option: string) {
  await page.getByRole('combobox', { name, exact: true }).click()
  await page.getByRole('option', { name: option, exact: true }).click()
}
/** A block of kind `kind` added: its first field then has the focus. */
async function add(page: Page, kind: string) {
  await choose(page, 'Kind', kind)
  await button(page, 'Add a block').click()
}
/** Types `text` in block `at`'s field `field`, and leaves it by Tab. */
async function type(page: Page, at: number, field: string, text: string) {
  const input = block(page, at).locator(`[data-field="${field}"]`).locator('input, textarea')
  await input.fill(text)
  await input.press('Tab')
}

test("the Workspace leads to the templates; Tetera's own open at their addresses", async ({
  page,
}) => {
  await page.goto('/#/workspace')
  await page.getByRole('link', { name: /^Reports/ }).click()
  await expect(page).toHaveURL(/#\/reports$/)
  await expect(library(page)).toHaveText([new RegExp(`^${DATASET}A dataset`), /^Recognition/])
  await expect(page.getByText('None saved yet.')).toBeVisible()
  await library(page).filter({ hasText: RECOGNITION }).click()
  await expect(page).toHaveURL(/#\/reports\/Recognition's%20summary$/)
  await expect(heading(page)).toHaveText(RECOGNITION)
  await expect.poll(() => kinds(page)).toEqual(['text', 'report', 'annotations', 'chart', 'table'])
  // Each block's form, from the server's schema: its Markdown in lines, its artifact by name.
  await expect(block(page, 0).locator('[data-field="markdown"] textarea')).toHaveValue(
    'Of project *{project}*, made on {date}.',
  )
  await expect(block(page, 1).locator('[data-field="artifact"] input')).toHaveValue('summary')
  await expect(block(page, 3).locator('[data-field="column"] input')).toHaveValue('area')
  await expect(page.locator('#template-unsavable')).toHaveText(
    "One of Tetera's own has this name: save it as another.",
  )
  await expect(button(page, 'Delete')).toHaveCount(0)
  // The rail marks the Workspace.
  await expect(page.locator('nav a[aria-current]')).toHaveText(/Workspace/)
  await library(page).filter({ hasText: DATASET }).click()
  await expect.poll(() => kinds(page)).toEqual(['text', 'frame', 'measurements'])
})

test('a template saved as another, its blocks set, moved and removed, is the same after a reload', async ({
  page,
  server,
}) => {
  await page.goto(`/#/reports/${encodeURIComponent(RECOGNITION)}`)
  await expect(heading(page)).toHaveText(RECOGNITION)
  await button(page, 'Save as…').click()
  await page.getByRole('dialog').getByRole('textbox').fill('Mine')
  await page.getByRole('dialog').getByRole('button', { name: 'Save', exact: true }).click()
  await expect(heading(page)).toHaveText('Mine')
  await expect(page).toHaveURL(/#\/reports\/Mine$/)
  await expect(library(page).last()).toHaveText(/^MineChanged \d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/)
  // Its title, and a frame's region of its frame through a look, added at the end.
  const title = page.locator('.about input').nth(2)
  await title.fill('{name}: what the nuclei were')
  await title.press('Tab')
  await add(page, 'Frame')
  await expect(block(page, 5).locator('[data-field="frame"] input')).toBeFocused()
  await block(page, 5).getByText('More settings').click()
  await block(page, 5).getByRole('button', { name: 'Set', exact: true }).click()
  await type(page, 5, 'region.x', '2000')
  await type(page, 5, 'region.y', '1200')
  await type(page, 5, 'region.width', '800')
  await type(page, 5, 'region.height', '600')
  await type(page, 5, 'look.white', '4095')
  await type(page, 5, 'caption', 'Its corner')
  // A heading, moved to the top by key, and the table removed.
  await add(page, 'Heading')
  await type(page, 6, 'text', 'What was found')
  await block(page, 6).locator('[data-field="text"] input').focus()
  for (let i = 0; i < 6; i++) await page.keyboard.press('Alt+ArrowUp')
  await expect
    .poll(() => kinds(page))
    .toEqual(['heading', 'text', 'report', 'annotations', 'chart', 'table', 'frame'])
  await button(page, 'Remove block 6').click()
  await expect
    .poll(() => kinds(page))
    .toEqual(['heading', 'text', 'report', 'annotations', 'chart', 'frame'])
  // Undone and redone by the buttons.
  await button(page, 'Undo').click()
  await expect.poll(() => kinds(page)).toHaveLength(7)
  await button(page, 'Redo').click()
  await button(page, 'Save').click()
  await expect(page.locator('#template-unsavable')).toHaveText(
    'Nothing to save: it is as it was saved.',
  )
  // As the server keeps it, and as the page opens it again.
  const kept = await act(new Api(server.url), '/reports/get_template', { name: 'Mine' })
  expect(kept.title).toBe('{name}: what the nuclei were')
  expect(kept.blocks[0]).toEqual({ kind: 'heading', text: 'What was found', level: 2 })
  expect(kept.blocks[5]).toEqual({
    kind: 'frame',
    frame: 0,
    region: { x: 2000, y: 1200, width: 800, height: 600 },
    look: { black: null, white: 4095, gamma: null },
    caption: 'Its corner',
  })
  await page.reload()
  await expect(heading(page)).toHaveText('Mine')
  await expect
    .poll(() => kinds(page))
    .toEqual(['heading', 'text', 'report', 'annotations', 'chart', 'frame'])
  await expect(block(page, 5).locator('[data-field="region.width"] input')).toHaveValue('800')
  // A chart, its bins chosen, added and saved.
  await add(page, 'Chart')
  await type(page, 6, 'artifact', 'nuclei')
  await type(page, 6, 'column', 'area')
  await block(page, 6).getByText('More settings').click()
  await type(page, 6, 'bins', '12')
  await button(page, 'Save').click()
  await expect(page.locator('#template-unsavable')).toHaveText(
    'Nothing to save: it is as it was saved.',
  )
  const again = await act(new Api(server.url), '/reports/get_template', { name: 'Mine' })
  expect(again.blocks[6]).toEqual({
    kind: 'chart',
    artifact: 'nuclei',
    column: 'area',
    chart: 'histogram',
    bins: 12,
  })
  // Deleted, asking first.
  await button(page, 'Delete').click()
  await page.getByRole('alertdialog').getByRole('button', { name: 'Delete' }).click()
  await expect(page).toHaveURL(/#\/reports$/)
  await expect(library(page)).toHaveCount(2)
})

test('a template the server refuses says why, and leaving its changes asks first', async ({
  page,
}) => {
  await page.goto('/#/reports')
  await button(page, 'New template').click()
  const about = page.locator('.about input')
  await about.nth(0).fill('Braces')
  await about.nth(0).press('Tab')
  await about.nth(2).fill('{name')
  await about.nth(2).press('Tab')
  await button(page, 'Save').click()
  await expect(page.locator('.template-editor > .refused')).toHaveText(
    'It couldn\'t be saved: invalid_argument: "{name": a brace alone: `{{` and `}}` are braces',
  )
  await library(page).filter({ hasText: DATASET }).click()
  await expect(page.getByRole('alertdialog')).toContainText('Drop the changes to Braces?')
  await page.getByRole('alertdialog').getByRole('button', { name: 'Drop them' }).click()
  await expect(heading(page)).toHaveText(DATASET)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the reports page passes axe in ${scheme}: the library, a template open, a list, and its dialogs`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/#/reports')
    await expect(library(page)).toHaveCount(2)
    expect(await axeFaults(page)).toEqual([])
    await library(page).filter({ hasText: RECOGNITION }).click()
    await expect(heading(page)).toHaveText(RECOGNITION)
    expect(await axeFaults(page)).toEqual([])
    // A block lacking what it needs, and a frame's look open.
    await add(page, 'Frame')
    await block(page, 5).getByText('More settings').click()
    await block(page, 5).getByRole('button', { name: 'Set', exact: true }).click()
    await add(page, 'Table')
    await expect(block(page, 6).locator('.lacking')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
    await page.getByRole('combobox', { name: 'Kind', exact: true }).click()
    await expect(page.getByRole('option')).toHaveCount(9)
    expect(await axeFaults(page, '[role="listbox"]')).toEqual([])
    await page.keyboard.press('Escape')
    await button(page, 'Save as…').click()
    await expect(page.getByRole('dialog')).toBeVisible()
    expect(await axeFaults(page, '[role="dialog"]')).toEqual([])
    await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click()
    await library(page).filter({ hasText: DATASET }).click()
    await expect(page.getByRole('alertdialog')).toBeVisible()
    expect(await axeFaults(page, '[role="alertdialog"]')).toEqual([])
  })
}
