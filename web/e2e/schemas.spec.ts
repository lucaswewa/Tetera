// Covers: src/ui/schema/, src/features/dev/
// A form from a schema in Chromium (Q87, P4.07c): one with every kind of field filled by keyboard
// alone; what it lacks, and a refusal, taken to; a list's items moved with the focus on them; and
// axe in both themes.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const PAGE = '/#/dev/gallery/schemas'
const field = (page: Page, path: string) => page.locator(`[data-field="${path}"]`)
const check = (page: Page) => page.getByRole('button', { name: 'Check' })
const value = async (page: Page) =>
  JSON.parse(await page.locator('pre').innerText()) as Record<string, unknown>
/** The path of the field that has the focus, and what is focused in it. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const at = document.activeElement
    return {
      path: at?.closest('[data-field]')?.getAttribute('data-field'),
      name: at?.getAttribute('aria-label') ?? at?.textContent?.trim(),
    }
  })

/** Tabs on to the field at `path`, or to what is named `name` in it. */
async function to(page: Page, path: string, name?: string): Promise<void> {
  for (let i = 0; i < 40; i++) {
    const at = await focused(page)
    if (at.path === path && (name === undefined || at.name === name)) return
    await page.keyboard.press('Tab')
  }
  throw new Error(`no Tab reached ${path}, ${name}`)
}

async function choose(page: Page, schema: string): Promise<void> {
  await field(page, 'schema').getByRole('combobox').click()
  await page.getByRole('option', { name: schema, exact: true }).click()
}

for (const scheme of ['light', 'dark'] as const) {
  test(`a form of every kind of field passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto(PAGE)
    await expect(page.locator('h1')).toBeVisible()
    expect(await axeFaults(page), 'as it starts').toEqual([])

    // All of it open, each thing it lacks said, and one refused.
    await page.locator('summary').click()
    await field(page, 'crop').getByRole('button', { name: 'Set' }).click()
    await field(page, 'tags').getByRole('button', { name: 'Add' }).click()
    await field(page, 'raw').getByRole('textbox').fill('{')
    await check(page).click()
    await expect(field(page, 'crop').getByText('Needed')).toHaveCount(2)
    await expect(field(page, 'raw')).toContainText('Not JSON')
    expect(await axeFaults(page), 'all of it wrong').toEqual([])

    await choose(page, 'scans.raster')
    await page.getByLabel('A refusal').fill('the stage is busy')
    await expect(page.getByRole('alert')).toHaveText('the stage is busy')
    expect(await axeFaults(page), 'refused').toEqual([])
  })
}

test('a form of every kind of field is filled by keyboard alone', async ({ page }) => {
  await page.goto(PAGE)
  await field(page, 'schema').getByRole('combobox').focus()
  const type = async (path: string, text: string) => {
    await to(page, path)
    await page.keyboard.type(text)
  }
  /** Chooses `option`, down the list from the one it opens on, each reached before the next. */
  const pick = async (path: string, ...down: string[]) => {
    await to(page, path)
    await page.keyboard.press('Enter')
    for (const [i, name] of down.entries()) {
      if (i > 0) await page.keyboard.press('ArrowDown')
      await expect(page.getByRole('option', { name, exact: true })).toBeFocused()
    }
    await page.keyboard.press('Enter')
    await expect(page.getByRole('listbox')).toBeHidden()
  }
  await type('name', 'n')
  await type('place.x', '1')
  await type('place.y', '-2.5')
  await pick('mode', 'Fast', 'Slow')
  await pick('light', 'Lamp', 'None')
  await type('at.tiles', '5')
  await type('points.0.x', '3')
  await type('points.0.y', '4')
  await to(page, 'tags', 'Add')
  await page.keyboard.press('Enter')
  await expect.poll(async () => (await focused(page)).path).toBe('tags.0')
  await page.keyboard.type('first')
  await type('size.0', '6')
  await type('size.1', '7')
  await to(page, 'turned')
  await page.keyboard.press('Space')
  await type('raw', '[true]')
  await page.keyboard.press('Tab')
  await expect(page.locator('summary')).toBeFocused()
  await page.keyboard.press('Enter')
  await type('settle_ms', '20')
  await pick('sure', 'Unset', 'On', 'Off')
  await to(page, 'crop', 'Set')
  await page.keyboard.press('Enter')
  await type('crop.x', '8')
  await type('crop.y', '9')
  while (!(await check(page).evaluate((button) => button === document.activeElement))) {
    await page.keyboard.press('Tab')
  }
  await page.keyboard.press('Enter')
  await expect(page.getByRole('status')).toHaveText('It lacks nothing.')
  expect(await value(page)).toEqual({
    name: 'n',
    count: 4,
    place: { x: 1, y: -2.5, z: null },
    mode: 'slow',
    light: 'none',
    at: { at: 'every', tiles: 5 },
    points: [{ x: 3, y: 4, z: null }],
    tags: ['first'],
    size: [6, 7],
    turned: true,
    raw: [true],
    settle_ms: 20,
    sure: false,
    colour: null,
    crop: { x: 8, y: 9, z: null },
    window: null,
  })
})

test('what it lacks, and a refusal, are taken to, under More settings too', async ({ page }) => {
  await page.goto(PAGE)
  await choose(page, 'scans.raster')
  const input = (path: string) => field(page, path).locator('input')
  await check(page).click()
  await expect(input('project')).toBeFocused()
  await expect(field(page, 'overlap')).toContainText('Needed')
  for (const path of ['project', 'name', 'x0', 'y0', 'x1', 'y1', 'overlap']) {
    await input(path).fill('1')
  }
  await check(page).click()
  await expect(page.getByRole('status')).toHaveText('It lacks nothing.')

  await expect(input('settle_ms')).toBeHidden()
  await page.getByLabel('A refusal').fill('its settle is 0 ms or more, not -1')
  await expect(input('settle_ms')).toBeFocused()
  await expect(input('settle_ms')).toHaveAccessibleDescription(
    /its settle is 0 ms or more, not -1$/,
  )
})

test('a list’s item is moved and removed, the focus staying on what was pressed', async ({
  page,
}) => {
  await page.goto(PAGE)
  await choose(page, 'scans.positions')
  const add = field(page, 'places').getByRole('button', { name: 'Add' })
  for (const name of ['a', 'b', 'c']) {
    await add.press('Enter')
    await expect.poll(async () => (await focused(page)).path).toMatch(/^places\.\d\.name$/)
    await page.keyboard.type(name)
  }
  const order = async () => ((await value(page)).places as { name: string }[]).map((p) => p.name)
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  await button('Move Places 3 up').press('Enter')
  await expect(button('Move Places 2 up')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(button('Move Places 1 down')).toBeFocused()
  expect(await order()).toEqual(['c', 'a', 'b'])
  await button('Remove Places 3').press('Enter')
  await expect(button('Remove Places 2')).toBeFocused()
  expect(await order()).toEqual(['c', 'a'])
})
