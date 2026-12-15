// The workflows' steps (P4.12a): what a person does, by pointer or by keyboard alone, and what
// they look for. By keyboard, a tab is opened by its digit, as the shell offers, and a control
// reached by Tab, or Shift+Tab, as a person would; nothing is clicked or focused by the script.

import { expect, type FileChooser, type Locator, type Page } from '@playwright/test'

/** The rail's tabs, by the digit that opens each (the shell's digits, P4.04a). */
export const DIGIT = {
  control: '1',
  scan: '2',
  gallery: '3',
  workspace: '4',
  settings: '5',
  logging: '6',
  about: '7',
  power: '8',
} as const

export type Tab = keyof typeof DIGIT

/** The sidebar's word for the connection. */
export const word = (page: Page) => page.locator('.connection-word')

/** Waits until the sidebar says the server is Online. */
export async function online(page: Page, timeout = 15_000) {
  await expect(word(page)).toHaveAttribute('data-state', 'online', { timeout })
}

/** Whether `target` has the focus. */
const focused = (target: Locator) =>
  target.evaluate((one) => one === document.activeElement || one.contains(document.activeElement))

/** Whether `target` comes before the focus in the page, so a person goes back to it. */
const behind = (target: Locator) =>
  target.evaluate((one) => {
    const at = document.activeElement
    if (at === null || at === document.body || one.contains(at)) return false
    return (at.compareDocumentPosition(one) & Node.DOCUMENT_POSITION_PRECEDING) !== 0
  })

/** Whether the focus is at the page's end: on the page itself, or the browser's, or where it was
 * before the last Tab, as headless Firefox, which has no address bar to go to, leaves it at the
 * last control. Each call remembers where the focus is, for the next. */
const atEnd = (page: Page) =>
  page.evaluate(() => {
    const kept = window as unknown as { tabbedFrom?: Element | null }
    const at = document.activeElement
    const stayed = kept.tabbedFrom === at
    kept.tabbedFrom = at
    return stayed || !document.hasFocus() || at === null || at === document.body
  })

/** Presses Tab, or Shift+Tab when `target` comes before the focus, until `target` has the
 * focus, or holds it: at most `most` presses. Chromium's Tab goes round the page; Firefox's
 * stops at its end (P4.12a′), so a control behind is gone back to, as a person does. */
export async function tabTo(page: Page, target: Locator, { most = 120 } = {}) {
  await target.waitFor()
  let key = (await behind(target)) ? 'Shift+Tab' : 'Tab'
  let turned = false
  await atEnd(page)
  for (let n = 0; n < most; n++) {
    if (await focused(target)) return
    await page.keyboard.press(key)
    // At the page's end, in Firefox: the control was behind a focus that had fallen to the page
    // itself, as a button pressed changed. Back the other way, once.
    if (!turned && (await atEnd(page))) {
      key = key === 'Tab' ? 'Shift+Tab' : 'Tab'
      turned = true
    }
  }
  throw new Error(`${target.toString()} wasn't reached by ${String(most)} presses of ${key}`)
}

/** Reaches `target` by keyboard: by Tab; or, in a toolbar, which is one Tab stop, by Tab to the
 * toolbar, then along it by the arrows. */
export async function reach(page: Page, target: Locator) {
  await target.waitFor()
  const toolbar = target.locator('xpath=ancestor::*[@role="toolbar"][1]')
  if ((await toolbar.count()) === 0) return tabTo(page, target)
  await tabTo(page, toolbar)
  await arrowTo(page, target, ['ArrowRight', 'ArrowLeft'])
}

/** Reaches `target` by keyboard, and presses `key` on it: Enter by default. */
export async function press(page: Page, target: Locator, key = 'Enter') {
  await reach(page, target)
  await page.keyboard.press(key)
}

/** Opens `tab` by its digit, the focus outside any field, as a person does: its heading then
 * has the focus. */
export async function openTab(page: Page, tab: Tab) {
  await page.keyboard.press(DIGIT[tab])
  await expect(page).toHaveURL(new RegExp(`#/${tab}`))
  await expect(page.locator('h1:focus')).toHaveCount(1)
}

/** Opens `tab` from the rail, by pointer. */
export async function clickTab(page: Page, tab: Tab) {
  await page
    .locator('nav.rail')
    .getByRole('link', { name: new RegExp(`^${tab}$`, 'i') })
    .click()
  await expect(page).toHaveURL(new RegExp(`#/${tab}`))
}

/** How a workflow is walked: by pointer, or by keyboard alone. */
export type Way = 'pointer' | 'keyboard'

/** A person going through the app one way: each step done by pointer, or by keyboard alone. */
export class Person {
  readonly page: Page
  readonly way: Way

  constructor(page: Page, way: Way) {
    this.page = page
    this.way = way
  }

  /** Opens `tab`: from the rail, or by its digit. */
  async open(tab: Tab) {
    if (this.way === 'pointer') await clickTab(this.page, tab)
    else await openTab(this.page, tab)
  }

  /** Presses `target`, a button or a link: clicked, or reached by Tab and pressed with Enter. */
  async press(target: Locator) {
    if (this.way === 'pointer') await target.click()
    else await press(this.page, target)
  }

  /** Turns `toggle`, a button that is pressed or not, on. */
  async toggleOn(toggle: Locator) {
    await expect(toggle).toHaveAttribute('aria-pressed', 'false')
    await this.press(toggle)
    await expect(toggle).toHaveAttribute('aria-pressed', 'true')
  }

  /** Turns `toggle` off. */
  async toggleOff(toggle: Locator) {
    await expect(toggle).toHaveAttribute('aria-pressed', 'true')
    await this.press(toggle)
    await expect(toggle).toHaveAttribute('aria-pressed', 'false')
  }

  /** Closes each notice open, as a person does when one covers what they want next: a warning
   * stays until it is closed, and may cover a switch in a small window (Checkpoint E). Each is
   * closed by itself, marked as it is pressed: a server Degraded under load can raise another
   * as one closes (P4.12a′), so their count needn't fall. At most `most`, as more may come. */
  async closeNotices(most = 20) {
    const close = this.page.getByRole('button', { name: 'Close the notice' })
    const pressed = this.page.locator('[data-closing]')
    for (let n = 0; n < most && (await close.count()) > 0; n++) {
      await close.first().evaluate((button) => button.setAttribute('data-closing', ''))
      await this.press(pressed)
      await expect(pressed).toHaveCount(0)
    }
  }

  /** Ticks `box`, a checkbox: clicked, or reached by Tab and ticked with Space. */
  async tick(box: Locator) {
    if (this.way === 'pointer') await box.check()
    else await press(this.page, box, 'Space')
    await expect(box).toBeChecked()
  }

  /** Puts `text` in `field` in place of what it held, and commits it with Enter when `enter`. */
  async type(field: Locator, text: string, enter = false) {
    if (this.way === 'pointer') await field.fill(text)
    else {
      await tabTo(this.page, field)
      await this.page.keyboard.press('ControlOrMeta+A')
      await this.page.keyboard.press('Backspace')
      await this.page.keyboard.type(text)
    }
    if (enter) await this.page.keyboard.press('Enter')
  }

  /** Chooses `option` from the list `trigger` opens: clicked, or opened with Enter and moved to
   * with the arrows. */
  async pick(trigger: Locator, option: string | RegExp) {
    const chosen = this.page.getByRole('option', { name: option, exact: true })
    if (this.way === 'pointer') {
      await trigger.click()
      await chosen.click()
    } else {
      await press(this.page, trigger)
      await chosen.waitFor()
      await arrowTo(this.page, chosen)
      await this.page.keyboard.press('Enter')
    }
    await expect(chosen).toHaveCount(0)
  }

  /** Chooses `option`, a button of a group of which one is pressed: clicked, or the group
   * reached by Tab, which stops at the pressed one, then moved to with the arrows and pressed
   * with Space. */
  async toggle(group: Locator, option: string) {
    const chosen = group.getByRole('button', { name: option, exact: true })
    if (this.way === 'pointer') await chosen.click()
    else {
      await tabTo(this.page, group)
      await arrowTo(this.page, chosen)
      await this.page.keyboard.press('Space')
    }
    await expect(chosen).toHaveAttribute('aria-pressed', 'true')
  }

  /** Opens `item`, one of a grid that is one Tab stop: clicked, or the grid reached by Tab,
   * then the item by the arrows along its rows, and opened with Enter. */
  async openIn(grid: Locator, item: Locator) {
    if (this.way === 'pointer') await item.click()
    else {
      await tabTo(this.page, grid)
      await arrowTo(this.page, item, ['ArrowRight', 'ArrowLeft'])
      await this.page.keyboard.press('Enter')
    }
  }

  /** Chooses `files` in the file chooser `trigger` opens, as a person does in the system's
   * dialog: Playwright stands in for that dialog, which no page can drive. */
  async choose(trigger: Locator, files: Parameters<FileChooser['setFiles']>[0]) {
    const asked = this.page.waitForEvent('filechooser')
    await this.press(trigger)
    await (await asked).setFiles(files)
  }
}

/** Presses Down, then Up, or the keys given, until `target` has the focus, as in an open
 * list. */
async function arrowTo(page: Page, target: Locator, keys = ['ArrowDown', 'ArrowUp']) {
  for (const key of keys) {
    for (let n = 0; n < 30; n++) {
      if (await focused(target)) return
      await page.keyboard.press(key)
    }
  }
  throw new Error(`${target.toString()} wasn't reached by the arrows`)
}
