// Covers: src/ui/, src/features/dev/
// The controls in Chromium (ADR-0038): the gallery's pages pass axe in both themes, the
// controls' page with a refusal showing too; and each control is reached and used by keyboard
// alone. The tabs are the shell's spec's.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const PAGES = { gallery: '/#/dev/gallery', controls: '/#/dev/gallery/controls' }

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
  test(`the gallery's pages pass axe in ${scheme}`, async ({ page }) => {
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

test('the controls are reached in order by Tab, the disabled ones passed over', async ({
  page,
}) => {
  await page.goto(PAGES.controls)
  await expect(page.locator('h1')).toBeVisible()
  const inStates = ['text', 'number', 'checkbox', 'switch'].flatMap((kind) =>
    ['enabled', 'readonly', 'invalid'].map((state) => `${kind}-${state}`),
  )
  const expected = [
    'a',
    ...inStates,
    ...['text', 'number', 'checkbox', 'switch'].map((kind) => `${kind}-alone`),
    ...['primary', 'outlined', 'danger', 'bare'].map((kind) => `button-${kind}`),
    'icon-button',
  ]
  const order: (string | undefined)[] = []
  while (order.length < expected.length) {
    await page.keyboard.press('Tab')
    order.push(await focused(page))
  }
  expect(order).toEqual(expected)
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

test('a checkbox by Space alone, not Enter; read-only, reached and not changed; its label a target', async ({
  page,
}) => {
  await page.goto(PAGES.controls)
  const box = control(page, 'checkbox-enabled').getByRole('checkbox')
  await box.focus()
  await page.keyboard.press('Space')
  await expect(box).toHaveAttribute('aria-checked', 'true')
  await expect(value(page, 'checkbox-enabled')).toHaveText('Value: true')
  await page.keyboard.press('Enter')
  await expect(value(page, 'checkbox-enabled'), 'Enter is not for a checkbox').toHaveText(
    'Value: true',
  )
  await page.keyboard.press('Space')
  await expect(value(page, 'checkbox-enabled')).toHaveText('Value: false')

  await page.keyboard.press('Tab')
  expect(await focused(page)).toBe('checkbox-readonly')
  for (const key of ['Space', 'Enter']) {
    await page.keyboard.press(key)
    await expect(value(page, 'checkbox-readonly'), key).toHaveText('Value: true')
  }

  // The field's label, pressed by the pointer, turns the checkbox it labels.
  await control(page, 'checkbox-enabled').locator('label').click()
  await expect(value(page, 'checkbox-enabled')).toHaveText('Value: true')
})

test('a switch by Space and by Enter; read-only, reached and not changed', async ({ page }) => {
  await page.goto(PAGES.controls)
  const toggle = control(page, 'switch-enabled').getByRole('switch')
  await toggle.focus()
  await page.keyboard.press('Space')
  await expect(toggle).toHaveAttribute('aria-checked', 'true')
  await expect(value(page, 'switch-enabled')).toHaveText('Value: true')
  await page.keyboard.press('Enter')
  await expect(value(page, 'switch-enabled')).toHaveText('Value: false')

  await page.keyboard.press('Tab')
  expect(await focused(page)).toBe('switch-readonly')
  for (const key of ['Space', 'Enter']) {
    await page.keyboard.press(key)
    await expect(value(page, 'switch-readonly'), key).toHaveText('Value: true')
    await expect(control(page, 'switch-readonly').getByRole('switch')).toHaveAttribute(
      'aria-checked',
      'true',
    )
  }
})

test('each button pressed by Enter and by Space; the icon button named', async ({ page }) => {
  await page.goto(PAGES.controls)
  const pressed = control(page, 'pressed')
  await expect(page.getByRole('button', { name: 'Close' })).toHaveCount(2)
  await control(page, 'button-primary').focus()
  for (const kind of ['primary', 'outlined', 'danger', 'bare', 'close']) {
    await page.keyboard.press(kind === 'outlined' || kind === 'bare' ? 'Space' : 'Enter')
    await expect(pressed, kind).toHaveText(`Value: "${kind}"`)
    await page.keyboard.press('Tab')
  }
})
