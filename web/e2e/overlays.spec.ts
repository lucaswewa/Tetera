// Covers: src/ui/, src/features/dev/, src/app/
// What floats, in Chromium (ADR-0038): each dialog by keyboard and by the pointer, the focus taken
// in, kept and given back; the notices by keyboard and on Playwright's clock; and axe in both
// themes with each open.

import type { Locator, Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const PAGE = '/#/dev/gallery/overlays'
const control = (page: Page, name: string) => page.locator(`[data-control="${name}"]`)
const dialog = (page: Page) => page.locator('.ui-dialog')
const notices = (page: Page) => page.locator('.notice')
/**
 * Two frames drawn. reka-ui listens for a press beside a dialog only a moment after it shows, so
 * the press that opened it can't close it: a press in the first frame or two is missed.
 */
const settled = (page: Page) =>
  page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  )
const raise = async (page: Page, ...levels: string[]) => {
  for (const level of levels) await control(page, `raise-${level}`).click()
}

for (const scheme of ['light', 'dark'] as const) {
  test(`what floats passes axe in ${scheme}, closed and open`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto(PAGE)
    await expect(page.locator('h1')).toBeVisible()
    expect(await axeFaults(page), 'closed').toEqual([])

    await raise(page, 'info', 'success', 'warning')
    await expect(notices(page)).toHaveCount(3)
    expect(await axeFaults(page), 'notices').toEqual([])
    await page.locator('.notice').first().press('Escape')
    await raise(page, 'failure')
    await expect(page.locator('.notice.failure')).toBeVisible()
    expect(await axeFaults(page), "a failure's notice").toEqual([])

    // The page behind is hidden from a screen reader while a dialog is open: the dialog alone.
    for (const opener of ['rename', 'delete']) {
      await control(page, opener).click()
      await expect(dialog(page)).toBeVisible()
      expect(await axeFaults(page, '.ui-dialog'), opener).toEqual([])
      await page.keyboard.press('Escape')
      await expect(dialog(page)).toBeHidden()
    }
  })
}

test('a dialog by keyboard: the focus taken in, kept in, and given back', async ({ page }) => {
  await page.goto(PAGE)
  const opener = control(page, 'rename')
  await opener.focus()
  await page.keyboard.press('Enter')
  const name = dialog(page).getByRole('textbox', { name: 'Name' })
  await expect(name).toBeFocused()
  await expect(page.getByRole('dialog')).toHaveAccessibleName('Rename the slide')
  await expect(page.getByRole('dialog')).toHaveAccessibleDescription(
    'The name its images are saved under.',
  )
  // Round the dialog, and never out of it.
  await page.keyboard.press('Tab')
  await expect(dialog(page).getByRole('button', { name: 'Cancel' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(dialog(page).getByRole('button', { name: 'Rename' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(name).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  await expect(dialog(page).getByRole('button', { name: 'Rename' })).toBeFocused()

  await name.fill('slide-5')
  await dialog(page).getByRole('button', { name: 'Rename' }).press('Enter')
  await expect(dialog(page)).toBeHidden()
  await expect(control(page, 'named')).toHaveText('Named: slide-5')
  await expect(opener).toBeFocused()

  await page.keyboard.press('Space')
  await expect(name).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(dialog(page)).toBeHidden()
  await expect(control(page, 'named'), 'Escape changes nothing').toHaveText('Named: slide-5')
  await expect(opener).toBeFocused()
})

test('a dialog by the pointer: a press beside it closes it, the focus given back', async ({
  page,
}) => {
  await page.goto(PAGE)
  await control(page, 'rename').click()
  await expect(dialog(page)).toBeVisible()
  await settled(page)
  // The page behind doesn't take the pointer while the dialog is open.
  await page.mouse.click(5, 5)
  await expect(dialog(page)).toBeHidden()
  await expect(control(page, 'rename')).toBeFocused()
})

test('an alert dialog: opened on Cancel, deaf to a press beside it, Escape as no', async ({
  page,
}) => {
  await page.goto(PAGE)
  const opener = control(page, 'delete')
  await opener.focus()
  await page.keyboard.press('Enter')
  const alert = page.getByRole('alertdialog')
  await expect(alert).toHaveAccessibleName('Delete slide-4?')
  await expect(alert.getByRole('button', { name: 'Cancel' })).toBeFocused()
  await settled(page)
  await page.mouse.click(5, 5)
  await settled(page)
  await expect(alert, 'a press beside it').toBeVisible()
  await page.keyboard.press('Escape')
  await expect(alert).toBeHidden()
  await expect(control(page, 'deleted')).toHaveText('Deleted: 0')
  await expect(opener).toBeFocused()

  await page.keyboard.press('Enter')
  await expect(alert.getByRole('button', { name: 'Cancel' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(alert.getByRole('button', { name: 'Delete' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(alert).toBeHidden()
  await expect(control(page, 'deleted')).toHaveText('Deleted: 1')
  await expect(opener).toBeFocused()
})

test('notices by keyboard: F8 to them, Escape for the one with the focus, then back', async ({
  page,
}) => {
  await page.goto(PAGE)
  await raise(page, 'failure', 'warning')
  const fail = control(page, 'raise-failure')
  await fail.focus()
  await page.keyboard.press('Escape')
  await expect(notices(page), 'an Escape on the page').toHaveCount(2)

  await page.keyboard.press('F8')
  const [failure, warning] = [notices(page).nth(0), notices(page).nth(1)]
  await expect(failure).toBeFocused()
  await expect(failure).toHaveAccessibleName('Failed: The stage stopped: a limit switch was hit.')
  await page.keyboard.press('Tab')
  await expect(failure.getByRole('button', { name: 'Close the notice' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(warning).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(notices(page)).toHaveCount(1)
  await expect(notices(page).first()).toHaveAttribute('data-level', 'failure')
  await expect(notices(page).first(), 'the focus passed on').toBeFocused()
  await page.keyboard.press('Escape')
  await expect(notices(page)).toHaveCount(0)
  await expect(fail, 'and back where it was').toBeFocused()
})

test('an Escape in a dialog closes the dialog, and leaves the notices', async ({ page }) => {
  await page.goto(PAGE)
  await raise(page, 'warning')
  await control(page, 'rename').click()
  await expect(dialog(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(dialog(page)).toBeHidden()
  await expect(notices(page)).toHaveCount(1)
})

test('notices on the clock: three at once, the rest waiting, and time stopped while looked at', async ({
  page,
}) => {
  await page.clock.install()
  await page.goto(PAGE)
  await raise(page, 'info', 'success', 'warning', 'failure')
  await expect(notices(page)).toHaveCount(3)
  const levels = () => notices(page).evaluateAll((all) => all.map((n) => n.dataset.level))
  expect(await levels()).toEqual(['info', 'success', 'warning'])
  await page.mouse.move(5, 5)
  await page.clock.runFor(5000)
  await expect(notices(page)).toHaveCount(3)
  await page.clock.runFor(1500)
  await expect(notices(page)).toHaveCount(2)
  expect(await levels(), 'what waited shows').toEqual(['warning', 'failure'])
  await page.clock.runFor(60_000)
  expect(await levels(), 'a warning and a failure stay').toEqual(['warning', 'failure'])

  await raise(page, 'info')
  await notices(page).last().hover()
  await page.clock.runFor(30_000)
  await expect(notices(page), 'under the pointer').toHaveCount(3)
  await page.mouse.move(5, 5)
  await page.clock.runFor(6500)
  await expect(notices(page)).toHaveCount(2)
})

test("in a contrast theme, a notice's stripe and a dialog's edge are drawn", async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active' })
  await page.goto(PAGE)
  const drawn = (locator: Locator, side: 'Top' | 'Left') =>
    locator.evaluate((e, side) => {
      const style = getComputedStyle(e)
      const colour = style.getPropertyValue(`border-${side.toLowerCase()}-color`)
      return [style.getPropertyValue(`border-${side.toLowerCase()}-style`), colour]
    }, side)
  await raise(page, 'failure')
  expect((await drawn(notices(page).first(), 'Left'))[0]).toBe('solid')
  await control(page, 'rename').click()
  expect((await drawn(dialog(page), 'Top'))[0]).toBe('solid')
})
