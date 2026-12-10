// Covers: src/ui/, src/features/dev/, src/app/
// The choosers in Chromium (ADR-0038): the select, the toggle group and tooltips by keyboard
// alone, each of reka-ui's quirks the components work around, and axe in both themes with each
// one open.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const PAGE = '/#/dev/gallery/choosers'
const control = (page: Page, name: string) => page.locator(`[data-control="${name}"]`)
const value = (page: Page, name: string) => control(page, name).locator('output')
const trigger = (page: Page, name: string) => control(page, name).getByRole('combobox')
const list = (page: Page) => page.getByRole('listbox')
/** A tooltip as drawn, and its hidden copy, which describes its control to a screen reader. */
const tip = (page: Page) => page.locator('.ui-tooltip')
const said = (page: Page) => page.getByRole('tooltip', { includeHidden: true })

/** Two frames drawn: whatever a scroll or a focus set going has happened. */
const settled = (page: Page) =>
  page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  )

for (const scheme of ['light', 'dark'] as const) {
  test(`the choosers pass axe in ${scheme}, closed and open`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto(PAGE)
    await expect(page.locator('h1')).toBeVisible()
    expect(await axeFaults(page), 'closed').toEqual([])

    await trigger(page, 'select-enabled').focus()
    await page.keyboard.press('Enter')
    await expect(list(page)).toBeVisible()
    // The page behind is hidden from a screen reader while the list is open: the list alone.
    expect(await axeFaults(page, '[role="listbox"]'), 'a list open').toEqual([])
    await page.keyboard.press('Escape')
    await expect(list(page)).toBeHidden()

    await control(page, 'tooltip-button').focus()
    await expect(tip(page)).toBeVisible()
    expect(await axeFaults(page), 'a tooltip shown').toEqual([])
  })
}

test('a select by keyboard: opened, moved past what is switched off, chosen and left', async ({
  page,
}) => {
  await page.goto(PAGE)
  const field = trigger(page, 'select-enabled')
  await field.focus()
  await page.keyboard.press('Enter')
  await expect(list(page)).toBeVisible()
  await expect(page.getByRole('option', { name: '10×' })).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('option', { name: '40×' })).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('option', { name: '40×' }), 'the oil is switched off').toBeFocused()
  await page.keyboard.press('Enter')
  await expect(list(page)).toBeHidden()
  await expect(value(page, 'select-enabled')).toHaveText('Value: "o40"')
  await expect(field).toHaveText('40×')
  await expect(field).toBeFocused()

  // Escape leaves it as it was.
  await page.keyboard.press('Space')
  await expect(list(page)).toBeVisible()
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Escape')
  await expect(list(page)).toBeHidden()
  await expect(value(page, 'select-enabled')).toHaveText('Value: "o40"')
})

test("a select's field never shows its placeholder once chosen, not for a moment", async ({
  page,
}) => {
  await page.goto(PAGE)
  const field = trigger(page, 'select-alone')
  await expect(field).toHaveText('Choose one')
  await field.focus()
  await page.keyboard.press('Enter')
  await page.getByRole('option', { name: '10×' }).press('Enter')
  await expect(field).toHaveText('10×')

  // Every text the field shows while another is chosen, however briefly.
  await field.evaluate((element) => {
    const seen: string[] = []
    ;(window as unknown as { seen: string[] }).seen = seen
    new MutationObserver(() => seen.push(element.textContent?.trim() ?? '')).observe(element, {
      subtree: true,
      childList: true,
      characterData: true,
    })
  })
  await page.keyboard.press('Enter')
  await page.getByRole('option', { name: '20×' }).press('Enter')
  await expect(field).toHaveText('20×')
  await settled(page)
  const seen = await page.evaluate(() => (window as unknown as { seen: string[] }).seen)
  expect(seen.length).toBeGreaterThan(0)
  expect(seen.filter((text) => text !== '20×' && text !== '10×')).toEqual([])
})

test('a read-only select is reached, and neither opens nor takes a letter', async ({ page }) => {
  await page.goto(PAGE)
  const field = trigger(page, 'select-readonly')
  await field.focus()
  await expect(field).toHaveAttribute('aria-readonly', 'true')
  for (const key of ['Enter', 'Space', 'ArrowDown', '4']) {
    await page.keyboard.press(key)
    await settled(page)
    await expect(list(page), key).toBeHidden()
    await expect(value(page, 'select-readonly'), key).toHaveText('Value: "o10"')
  }
  await field.click()
  await settled(page)
  await expect(list(page)).toBeHidden()
})

test('a toggle group by keyboard: reached on its choice, moved by the arrows, never none', async ({
  page,
}) => {
  await page.goto(PAGE)
  const group = control(page, 'toggle-enabled').getByRole('group')
  await expect(group).toHaveAccessibleName('Enabled')
  await control(page, 'select-invalid').getByRole('combobox').focus()
  await page.keyboard.press('Tab')
  await expect(group.getByRole('button', { name: '1 × 1' })).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await expect(group.getByRole('button', { name: '2 × 2' })).toBeFocused()
  await page.keyboard.press('Space')
  await expect(value(page, 'toggle-enabled')).toHaveText('Value: "b2"')
  await expect(group.getByRole('button', { name: '2 × 2' })).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('Enter')
  await expect(value(page, 'toggle-enabled'), 'never none').toHaveText('Value: "b2"')

  // Tab leaves the group; the disabled one is passed over; read-only is reached, unchanged.
  await page.keyboard.press('Tab')
  const readonly = control(page, 'toggle-readonly').getByRole('group')
  await expect(readonly.getByRole('button', { name: '2 × 2' })).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Space')
  await expect(value(page, 'toggle-readonly')).toHaveText('Value: "b2"')
})

test('a tooltip Tab scrolled to stays while its control has the focus, until Escape', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 400 })
  await page.goto(PAGE)
  // The focus just before the tooltip's control, and that control out of sight below.
  await control(page, 'toggle-alone').getByRole('button', { name: '2 × 2' }).focus()
  await page.evaluate(() => window.scrollTo(0, 0))
  await settled(page)
  expect(
    await control(page, 'tooltip-button').evaluate((e) => e.getBoundingClientRect().top),
  ).toBeGreaterThan(400)
  await page.keyboard.press('Tab')
  await expect(control(page, 'tooltip-button')).toBeFocused()
  await settled(page)
  expect(await page.evaluate(() => window.scrollY), 'Tab scrolled to it').toBeGreaterThan(0)
  await expect(said(page)).toHaveText('Takes a picture with the camera’s settings')
  await expect(control(page, 'tooltip-button')).toHaveAccessibleDescription(
    'Takes a picture with the camera’s settings',
  )
  await expect(tip(page)).toBeVisible()
  // On its surface, from the stylesheet for what is drawn at the page's root.
  expect(await tip(page).evaluate((e) => getComputedStyle(e).backgroundColor)).not.toBe(
    'rgba(0, 0, 0, 0)',
  )

  await page.keyboard.press('Escape')
  await expect(tip(page)).toBeHidden()
  await page.keyboard.press('Tab')
  await expect(control(page, 'tooltip-icon')).toBeFocused()
  await expect(said(page)).toHaveText('Settings')
  await expect(control(page, 'tooltip-icon')).toHaveAccessibleName('Settings')
  await expect(
    control(page, 'tooltip-icon'),
    'named once, not described too',
  ).toHaveAccessibleDescription('')
})

test('in a contrast theme, what a background showed is drawn by a line', async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active' })
  await page.goto(PAGE)
  const drawn = (locator: ReturnType<Page['locator']>, side: 'border' | 'outline') =>
    locator.evaluate((e, side) => {
      const style = getComputedStyle(e)
      const [kind, colour] =
        side === 'border'
          ? [style.borderTopStyle, style.borderTopColor]
          : [style.outlineStyle, style.outlineColor]
      // Drawn: a line, not clear, which is rgba(…, 0).
      return kind !== 'none' && !/^rgba\(.*, 0\)$/.test(colour)
    }, side)
  const underlined = (locator: ReturnType<Page['locator']>) =>
    locator.evaluate((e) => getComputedStyle(e).textDecorationLine)

  const group = control(page, 'toggle-enabled')
  expect(await underlined(group.locator('[aria-pressed="true"]')), 'the chosen').toBe('underline')
  expect(await underlined(group.locator('[aria-pressed="false"]').first())).toBe('none')

  await trigger(page, 'select-enabled').focus()
  await page.keyboard.press('Enter')
  await page.keyboard.press('ArrowDown')
  await settled(page)
  expect(await drawn(page.locator('[role="option"][data-highlighted]'), 'outline')).toBe(true)
  expect(
    await drawn(page.locator('[role="option"]:not([data-highlighted])').first(), 'outline'),
  ).toBe(false)
  await page.keyboard.press('Escape')

  await control(page, 'toggle-alone').locator('[aria-pressed="true"]').focus()
  await page.keyboard.press('Tab')
  await expect(tip(page)).toBeVisible()
  expect(await drawn(tip(page), 'border'), "the tooltip's edge").toBe(true)
})

test('a tooltip shows under the pointer, and its icon button is pressed through it', async ({
  page,
}) => {
  await page.goto(PAGE)
  await control(page, 'tooltip-close').hover()
  await expect(said(page)).toHaveText('Close')
  await page.mouse.move(0, 0)
  await expect(tip(page)).toBeHidden()

  // A press by the pointer focuses its control, but only the keyboard's focus holds a tooltip.
  await control(page, 'tooltip-button').click()
  await expect(control(page, 'tooltip-button')).toBeFocused()
  await page.mouse.move(0, 0)
  await settled(page)
  await expect(tip(page)).toBeHidden()
})
