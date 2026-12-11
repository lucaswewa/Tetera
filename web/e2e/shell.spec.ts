// Covers: src/app/, src/features/shell/, src/features/control/, src/features/scan/, src/features/gallery/, src/features/workspace/, src/features/settings/, src/features/logging/, src/features/about/, src/features/power/, src/ui/PaneLayout.vue, src/ui/TabPlaceholder.vue, src/ui/icons.ts, src/ui/base.css, src/host/title.ts, src/main.ts, index.html, vite.config.ts
// The shell in Chromium (P4.04a): the first page and its files from the server; every tab
// reached by keyboard alone, the Status Indicator passed on the way (P4.04b); the rail's sizes; axe on each tab in both themes; and the page
// without a server, which never flashes as the app opens, comes 2 s after the server goes and
// leaves with it, the tab kept, a tab asked for meanwhile loaded once the server is back.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { removeServer, startServer } from './server.ts'

/** The tabs in the rail's order: their labels, headings and addresses. */
const TABS = [
  ['Control', 'Control and Live View', 'control'],
  ['Scan', 'Scan workflow', 'scan'],
  ['Gallery', 'Gallery', 'gallery'],
  ['Workspace', 'Workspace', 'workspace'],
  ['Settings', 'Settings', 'settings'],
  ['Logging', 'Logging', 'logging'],
  ['About', 'About', 'about'],
  ['Power', 'Power', 'power'],
] as const

const heading = (page: Page) => page.locator('main h1')
const word = (page: Page) => page.locator('.connection-word')
const away = (page: Page) => page.locator('.server-away')

/** What has the keyboard's focus: its tag, and its text. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const at = document.activeElement
    return `${at?.tagName.toLowerCase()} ${at?.textContent?.trim() ?? ''}`
  })

/** The tab shown: its heading focused, its address, the rail's mark and the window's title. */
async function shown(page: Page, index: number) {
  const [label, title, path] = TABS[index]!
  await expect(heading(page)).toHaveText(title)
  await expect(heading(page)).toBeFocused()
  expect(new URL(page.url()).hash).toBe(`#/${path}`)
  await expect(page.locator('nav a[aria-current="page"]')).toHaveText(label)
  await expect(page).toHaveTitle(`${title} · Tetera`)
}

test('the first page and its files come from the server, without an error', async ({
  page,
  server,
}) => {
  const requested: string[] = []
  page.on('request', (request) => requested.push(request.url()))
  const answer = await page.goto('/')
  expect(answer?.status()).toBe(200)
  await expect(page).toHaveTitle('Control and Live View · Tetera')
  await expect(heading(page)).toHaveText('Control and Live View')
  await expect(word(page)).toHaveAttribute('data-state', 'online')
  expect(new URL(page.url()).hash).toBe('#/control')
  expect(requested.length).toBeGreaterThan(1)
  for (const url of requested) expect(url.startsWith(`${server.url}/`), url).toBe(true)
})

test('every tab is reached by keyboard alone: the skip button, the rail, and the digits', async ({
  page,
}) => {
  await page.goto('/')
  await expect(word(page)).toHaveAttribute('data-state', 'online')
  // First, the skip button, shown once it has the focus; it leads to the tab's heading.
  await page.keyboard.press('Tab')
  const skip = page.locator('button.skip')
  await expect(skip).toBeFocused()
  expect((await skip.boundingBox())?.width).toBeGreaterThan(40)
  await page.keyboard.press('Enter')
  await expect(heading(page)).toBeFocused()
  // Back from it, the Status Indicator at the rail's foot (P4.04b), then the rail, one Tab
  // stop, on the chosen tab; the arrows, Home and End move along it, and Enter opens a tab.
  const indicator = page.locator('nav .status-indicator')
  await page.keyboard.press('Shift+Tab')
  await expect(indicator).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  await page.keyboard.press('Shift+Tab')
  await expect(skip).toBeFocused()
  await page.keyboard.press('Tab')
  expect(await focused(page)).toBe('a Control')
  await page.keyboard.press('ArrowDown')
  expect(await focused(page)).toBe('a Scan')
  expect(new URL(page.url()).hash).toBe('#/control')
  await page.keyboard.press('Enter')
  await shown(page, 1)
  await page.keyboard.press('Shift+Tab')
  await expect(indicator).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  expect(await focused(page)).toBe('a Scan')
  await page.keyboard.press('End')
  expect(await focused(page)).toBe('a Power')
  await page.keyboard.press('ArrowDown')
  expect(await focused(page)).toBe('a Control')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Home')
  expect(await focused(page)).toBe('a Control')
  // The rail is one stop: Tab leaves it, for the indicator.
  await page.keyboard.press('Tab')
  await expect(indicator).toBeFocused()
  // Back, the stop is where it was left; then each tab in turn, from the rail.
  await page.keyboard.press('Shift+Tab')
  expect(await focused(page)).toBe('a Control')
  await page.keyboard.press('Enter')
  await shown(page, 0)
  for (let index = 1; index < TABS.length; index += 1) {
    await page.keyboard.press('Shift+Tab')
    await page.keyboard.press('Shift+Tab')
    await page.keyboard.press('ArrowDown')
    await page.keyboard.press('Enter')
    await shown(page, index)
  }
  // And each by its digit, from wherever the focus is but a field.
  for (const index of [2, 0, 7, 3, 6, 1, 5, 4]) {
    await page.keyboard.press(String(index + 1))
    await shown(page, index)
  }
})

test('the rail is 84 px wide, its tabs 64 px tall, the chosen filled; it fits 720 px, and scrolls below', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 720 })
  await page.goto('/#/control')
  await expect(heading(page)).toHaveText('Control and Live View')
  const rail = page.locator('nav')
  expect((await rail.boundingBox())?.width).toBe(84)
  for (const link of await rail.locator('a').all()) {
    expect((await link.boundingBox())?.height).toBe(64)
  }
  const chosen = await rail.locator('a[aria-current="page"]').evaluate((link) => {
    const probe = document.createElement('div')
    probe.style.background = 'var(--accent-fill)'
    document.body.append(probe)
    const fill = getComputedStyle(probe).backgroundColor
    probe.remove()
    return { fill, background: getComputedStyle(link).backgroundColor }
  })
  expect(chosen.background).toBe(chosen.fill)
  expect(await rail.evaluate((nav) => nav.scrollHeight <= nav.clientHeight)).toBe(true)
  // Control's pane is 400 px, beside the rail; Settings has none.
  const pane = await page.locator('.pane').boundingBox()
  expect(pane).toMatchObject({ x: 84, width: 400 })
  await page.keyboard.press('5')
  await expect(heading(page)).toHaveText('Settings')
  await expect(page.locator('.pane')).toHaveCount(0)
  // Shorter, the rail scrolls, and a tab moved to is scrolled into view.
  await page.setViewportSize({ width: 1280, height: 480 })
  expect(await rail.evaluate((nav) => nav.scrollHeight > nav.clientHeight)).toBe(true)
  await rail.locator('a[aria-current="page"]').focus()
  await page.keyboard.press('Home')
  await expect(rail.locator('a', { hasText: 'Control' })).toBeInViewport()
  await page.keyboard.press('End')
  await expect(rail.locator('a', { hasText: 'Power' })).toBeInViewport()
})

for (const scheme of ['light', 'dark'] as const) {
  test(`each tab, and the page without a server, pass axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/')
    await expect(word(page)).toHaveAttribute('data-state', 'online')
    for (const [index, [, title, path]] of TABS.entries()) {
      await page.keyboard.press(String(index + 1))
      await expect(heading(page)).toHaveText(title)
      expect(await axeFaults(page), path).toEqual([])
    }
    // The status Thing's socket closed as soon as it opens: the server is never heard.
    await page.routeWebSocket(/\/status\/ws$/, (socket) => socket.close())
    await page.reload()
    await expect(away(page)).toBeVisible()
    expect(await axeFaults(page), 'the page without a server').toEqual([])
  })
}

/** Records in the page, from its start, each change of the connection's word and of the page
 * without a server, with its time. */
async function watchShell(page: Page) {
  await page.addInitScript(() => {
    const seen: { at: number; state: string | null; away: boolean }[] = []
    Object.assign(window, { seen })
    const look = () => {
      const state = document.querySelector('.connection-word')?.getAttribute('data-state') ?? null
      const away = document.querySelector('.server-away') !== null
      const last = seen.at(-1)
      if (last?.state !== state || last.away !== away)
        seen.push({ at: performance.now(), state, away })
    }
    new MutationObserver(look).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
    })
  })
  return () =>
    page.evaluate(
      () =>
        (window as unknown as { seen: { at: number; state: string | null; away: boolean }[] }).seen,
    )
}

test('the page without a server never flashes as the app opens', async ({ page }) => {
  const seen = await watchShell(page)
  await page.goto('/')
  await expect(word(page)).toHaveAttribute('data-state', 'online')
  await expect(heading(page)).toHaveText('Control and Live View')
  const changes = await seen()
  expect(changes.map((change) => change.state)).toContain('waiting')
  expect(changes.filter((change) => change.away)).toEqual([])
})

test('the page without a server comes 2 s after it goes, and leaves with it; the tab kept, and a tab asked for meanwhile loaded', async ({
  page,
}) => {
  // A server of the test's own, as it is stopped and started again on its port.
  let server = await startServer()
  try {
    const seen = await watchShell(page)
    await page.goto(`${server.url}/#/control`)
    await expect(word(page)).toHaveAttribute('data-state', 'online')
    // The tab's element, marked: the same one, unmounted never, once the server is back.
    await heading(page).evaluate((element) => (element.dataset.kept = 'yes'))

    expect(await server.stop()).toBe(0)
    await expect(word(page)).toHaveAttribute('data-state', 'lost', { timeout: 3_000 })
    await expect(away(page)).toBeVisible({ timeout: 5_000 })
    await expect(away(page).locator('h1')).toHaveText("The server isn't answering")
    await expect(away(page)).toContainText('The app has lost the server.')
    await expect(page.locator('main h1[data-kept="yes"]')).toBeHidden()
    await expect(page.locator('main h1[data-kept="yes"]')).toHaveCount(1)
    const changes = await seen()
    const lost = changes.find((change) => change.state === 'lost')!
    const shown = changes.find((change) => change.away)!
    expect(shown.at - lost.at).toBeGreaterThanOrEqual(1_950)
    expect(shown.at - lost.at).toBeLessThan(2_600)

    server = await startServer({ folder: server.folder, port: server.port })
    await expect(word(page)).toHaveAttribute('data-state', 'online', { timeout: 20_000 })
    await expect(away(page)).toHaveCount(0)
    await expect(page.locator('main h1[data-kept="yes"]')).toBeVisible()
    await expect(page.locator('main h1[data-kept="yes"]')).toHaveText('Control and Live View')

    // Gone again, Gallery is asked for: its page can't be loaded, and the rail still marks
    // Control. Back, the server gives it.
    const unreached: string[] = []
    page.on('console', (line) => {
      if (line.text() === 'Failed to load resource: net::ERR_CONNECTION_REFUSED') {
        unreached.push(new URL(line.location().url).pathname)
      }
    })
    expect(await server.stop()).toBe(0)
    await expect(away(page)).toBeVisible({ timeout: 5_000 })
    await page.locator('nav a', { hasText: 'Gallery' }).click()
    await expect
      .poll(() => unreached.some((path) => /^\/assets\/GalleryTab-.+\.js$/.test(path)))
      .toBe(true)
    await expect(page.locator('nav a[aria-current="page"]')).toHaveText('Control')
    server = await startServer({ folder: server.folder, port: server.port })
    await expect(word(page)).toHaveAttribute('data-state', 'online', { timeout: 20_000 })
    await expect(heading(page)).toHaveText('Gallery')
    await expect(page.locator('nav a[aria-current="page"]')).toHaveText('Gallery')
    await expect(page).toHaveTitle('Gallery · Tetera')
  } finally {
    await server.stop()
    await removeServer(server)
  }
})
