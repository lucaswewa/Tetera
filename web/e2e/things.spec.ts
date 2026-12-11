// Covers: src/features/dev/ThingsPage.vue, src/api/, src/app/
// The developer's page of Things in Chromium (P4.03a′): it passes axe in both themes; by
// keyboard, an action is run to its end and a write is refused in the camera's words; a move is
// cancelled from the page; and every Thing's properties are read.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const property = (page: Page, name: string) => page.locator(`[data-property="${name}"]`)
const action = (page: Page, name: string) => page.locator(`[data-action="${name}"]`)

/** The page of `thing`, once each of its properties has been read. */
async function open(page: Page, thing: string) {
  await page.goto(`/#/dev/things/${thing}`)
  await expect(page.locator('h2')).toHaveText(thing)
  await expect(page.locator('[data-property] output')).not.toContainText(['Reading…'])
}

for (const scheme of ['light', 'dark'] as const) {
  test(`the page passes axe in ${scheme}, with an action's end and a refusal showing`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/#/dev/things')
    await expect(page.locator('nav a')).toHaveCount(20)
    expect(await axeFaults(page), 'the Things').toEqual([])
    await open(page, 'camera')
    await action(page, 'stop_streaming').getByRole('button', { name: 'Run' }).click()
    await expect(action(page, 'stop_streaming').locator('output')).toHaveText('Completed: null')
    await property(page, 'exposure').locator('input').fill('50000')
    await property(page, 'exposure').getByRole('button', { name: 'Write' }).click()
    await expect(property(page, 'exposure').locator('.error')).toBeVisible()
    expect(await axeFaults(page), 'the camera').toEqual([])
  })
}

test('by keyboard, an action is run to its end, and a write is refused', async ({ page }) => {
  await open(page, 'camera')
  // A value the camera refuses, typed and sent with Enter: its words, under the field.
  const exposure = property(page, 'exposure').locator('input')
  await exposure.focus()
  await page.keyboard.press('ControlOrMeta+A')
  await page.keyboard.type('50000')
  await page.keyboard.press('Enter')
  await expect(property(page, 'exposure').locator('.error')).toHaveText(
    'the camera exposes 0.1 to 10000 ms, not 50000',
  )
  await expect(exposure).toHaveAttribute('aria-invalid', 'true')
  await expect(exposure).toBeFocused()

  // From the action's input, Tab to Run, and Enter.
  await action(page, 'start_streaming').locator('input').focus()
  await page.keyboard.press('Tab')
  await expect(action(page, 'start_streaming').getByRole('button', { name: 'Run' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(action(page, 'start_streaming').locator('output')).toHaveText('Completed: null')
  // The Thing is read again after it: the camera streams.
  await expect(property(page, 'streaming').locator('output')).toHaveText('true')
  // A second start is refused by the camera, which streams already.
  await action(page, 'start_streaming').getByRole('button', { name: 'Run' }).press('Enter')
  await expect(action(page, 'start_streaming').locator('output')).toHaveText(/^Failed: busy: /)
  await action(page, 'stop_streaming').getByRole('button', { name: 'Run' }).press('Enter')
  await expect(property(page, 'streaming').locator('output')).toHaveText('false')
})

test('a move is cancelled from the page, and the stage stops short', async ({ page }) => {
  await open(page, 'stage')
  const move = action(page, 'move_to')
  await move.locator('input').fill('{"x": 90000, "y": 2000, "z": 1002, "speed": 100}')
  await move.getByRole('button', { name: 'Run' }).click()
  await expect(move.locator('output')).toHaveText('Running…')
  await move.getByRole('button', { name: 'Cancel' }).click()
  await expect(move.locator('output')).toHaveText('Cancelled')
  await expect(move.getByRole('button', { name: 'Cancel' })).toHaveCount(0)
  // The Thing is read again once the stage shows itself still.
  await page.getByRole('button', { name: 'Read again' }).click()
  await expect(property(page, 'moving').locator('output')).toHaveText('false')
  const position = JSON.parse(await property(page, 'position').locator('output').innerText()) as {
    x: number
  }
  expect(position.x).toBeLessThan(90_000)
})

test("every Thing's properties are read, each a value", async ({ page }) => {
  await page.goto('/#/dev/things')
  const names = await page.locator('nav a').allInnerTexts()
  expect(names).toHaveLength(20)
  for (const name of names) {
    await page.locator('nav a', { hasText: new RegExp(`^${name}$`) }).click()
    await expect(page.locator('h2')).toHaveText(name)
    await expect(page.locator('[data-property] output')).not.toContainText(['Reading…'])
    await expect(page.locator('[data-property] output.unread'), name).toHaveCount(0)
  }
})
