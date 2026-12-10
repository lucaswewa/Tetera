// Covers: src/ui/, src/features/dev/, src/app/
// The fields in Chromium (ADR-0038): every page so far passes axe in both themes, the controls'
// page with a refusal showing too; and each field is reached and used by keyboard alone.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const PAGES = { welcome: '/#/', gallery: '/#/dev/gallery', controls: '/#/dev/gallery/controls' }

const control = (page: Page, name: string) => page.locator(`[data-control="${name}"]`)
const input = (page: Page, name: string) => control(page, name).locator('input')
const value = (page: Page, name: string) => control(page, name).locator('output')
/** The control that has the keyboard's focus, by its name on the page. */
const focused = (page: Page) =>
  page.evaluate(
    () =>
      (document.activeElement?.closest('[data-control]') as HTMLElement | null)?.dataset.control ??
      document.activeElement?.tagName.toLowerCase(),
  )

for (const scheme of ['light', 'dark'] as const) {
  test(`every page passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    for (const [name, route] of Object.entries(PAGES)) {
      await page.goto(route)
      await expect(page.locator('h1')).toBeVisible()
      expect(await axeFaults(page), name).toEqual([])
    }
    // A number refused, and saying why.
    await input(page, 'number-enabled').fill('abc')
    await input(page, 'number-enabled').press('Enter')
    await expect(control(page, 'number-enabled').locator('.refusal')).toHaveText('Not a number')
    expect(await axeFaults(page), 'a refusal').toEqual([])
  })
}

test('the fields are reached in order by Tab, the disabled ones passed over', async ({ page }) => {
  await page.goto(PAGES.controls)
  await expect(page.locator('h1')).toBeVisible()
  const order: (string | undefined)[] = []
  for (let i = 0; i < 9; i++) {
    await page.keyboard.press('Tab')
    order.push(await focused(page))
  }
  expect(order).toEqual([
    'a',
    'text-enabled',
    'text-readonly',
    'text-invalid',
    'number-enabled',
    'number-readonly',
    'number-invalid',
    'text-alone',
    'number-alone',
  ])
})

test('a text field, typed into; read-only, reached and not changed', async ({ page }) => {
  await page.goto(PAGES.controls)
  await input(page, 'text-enabled').focus()
  await page.keyboard.type('Slide 4')
  await expect(value(page, 'text-enabled')).toHaveText('Value: "Slide 4"')
  await page.keyboard.press('Tab')
  expect(await focused(page)).toBe('text-readonly')
  await page.keyboard.type('more')
  await expect(value(page, 'text-readonly')).toHaveText('Value: "Slide 12"')
})

test('a number field, by keyboard alone: committed, stepped, refused and taken back', async ({
  page,
}) => {
  await page.goto(PAGES.controls)
  const number = input(page, 'number-enabled')
  const refusal = control(page, 'number-enabled').locator('.refusal')
  await number.focus()
  await page.keyboard.press('ControlOrMeta+A')
  await page.keyboard.type('12.5')
  await expect(value(page, 'number-enabled'), 'not as it is typed').toHaveText('Value: 10')
  await page.keyboard.press('Enter')
  await expect(value(page, 'number-enabled')).toHaveText('Value: 12.5')
  await page.keyboard.press('ArrowUp')
  await expect(value(page, 'number-enabled')).toHaveText('Value: 13')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await expect(value(page, 'number-enabled')).toHaveText('Value: 12')

  // A comma, committed by leaving: refused, said, and the focus moves on.
  await page.keyboard.press('ControlOrMeta+A')
  await page.keyboard.type('1,5')
  await page.keyboard.press('Tab')
  await expect(refusal).toHaveText('Use a point for decimals, as in 2.5')
  await expect(number).toHaveAttribute('aria-invalid', 'true')
  await expect(value(page, 'number-enabled')).toHaveText('Value: 12')
  expect(await focused(page)).toBe('number-readonly')

  // Back, out of range, then taken back with Escape.
  await page.keyboard.press('Shift+Tab')
  await page.keyboard.press('ControlOrMeta+A')
  await page.keyboard.type('101')
  await page.keyboard.press('Enter')
  await expect(refusal).toHaveText('At most 100')
  await page.keyboard.press('Escape')
  await expect(number).toHaveValue('12')
  await expect(refusal).toHaveText('')
  await expect(number).not.toHaveAttribute('aria-invalid', 'true')

  // Read-only: reached, and neither stepped nor changed.
  await page.keyboard.press('Tab')
  expect(await focused(page)).toBe('number-readonly')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.type('5')
  await page.keyboard.press('Enter')
  await expect(value(page, 'number-readonly')).toHaveText('Value: 10')
})
