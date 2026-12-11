// Covers: src/features/status/, src/features/notices/, src/app/StatusPanel.vue, src/app/AppShell.vue, src/ui/notices.ts
// The status and notices in Chromium (P4.04b), against a real server: the Status Indicator
// follows the roll-up within a second of the server telling it, read out as a word; a stage
// alarm is a notice, once, and homing it another; a refusal is raised in the server's words and
// kept in the history; and the panel passes axe in both themes.
//
// In WSL the clock check can take the roll-up to Degraded and back at any time, so the specs
// count only the notices of Fault, which nothing but the alarm raises.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const indicator = (page: Page) => page.locator('nav .status-indicator')
const panel = (page: Page) => page.locator('#status-panel')
const history = (page: Page) => panel(page).locator('ol > li')

/** Runs action `path` on the server at `url` with `input`, to its end: its invocation. */
async function run(url: string, path: string, input: unknown) {
  const posted = await fetch(`${url}/${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(input),
  })
  expect(posted.status, `POST ${path}`).toBe(201)
  const { href } = (await posted.json()) as { href: string }
  await expect
    .poll(async () => ((await (await fetch(href)).json()) as { status: string }).status, {
      message: path,
    })
    .toMatch(/^(completed|error|cancelled)$/)
}

/** The server at `url` in alarm, as a stage that hit its limit is: its next move fails. */
async function alarm(url: string) {
  await run(url, 'simulation/inject', { imperfection: 'stage_alarm' })
  await run(url, 'stage/move_by', { dx: 10, dy: 0, dz: 0 })
}

/** Records in the page, from its start, each level the indicator shows, with its time. */
async function watchLevel(page: Page) {
  await page.addInitScript(() => {
    const shown: { at: number; level: string | null }[] = []
    Object.assign(window, { shown })
    const look = () => {
      const level =
        document.querySelector('nav .status-indicator')?.getAttribute('data-level') ?? null
      if (shown.at(-1)?.level !== level) shown.push({ at: Date.now(), level })
    }
    new MutationObserver(look).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ['data-level'],
    })
  })
}

/** When the server's own socket first tells the roll-up at `level`, from now. */
function told(url: string, level: string): Promise<number> {
  const socket = new WebSocket(`${url.replace(/^http/, 'ws')}/status/ws`)
  socket.onopen = () =>
    socket.send(JSON.stringify({ messageType: 'addPropertyObservation', data: { status: true } }))
  return new Promise((resolve) => {
    socket.onmessage = (message) => {
      const said = JSON.parse(String(message.data)) as { data?: { status?: { level?: string } } }
      if (said.data?.status?.level !== level) return
      socket.close()
      resolve(Date.now())
    }
  })
}

test("the indicator follows the server's roll-up within a second, each change a notice", async ({
  page,
  server,
}) => {
  await watchLevel(page)
  await page.goto('/')
  await expect(indicator(page)).toHaveAttribute('data-level', /^(ok|degraded)$/)
  // Read out as a word, not its colour.
  await expect(indicator(page)).toHaveAccessibleName(/^Status: (OK|Degraded), no new notices$/)

  const fault = told(server.url, 'fault')
  await alarm(server.url)
  const at = await fault
  await expect(indicator(page)).toHaveAttribute('data-level', 'fault')
  await expect(indicator(page)).toHaveAccessibleName(/^Status: Fault, /)
  const shown = await page.evaluate(
    () => (window as unknown as { shown: { at: number; level: string }[] }).shown,
  )
  const showed = shown.find((one) => one.level === 'fault')?.at ?? Infinity
  expect(showed - at, 'shown after the server told it, ms').toBeLessThan(1_000)

  // The notice is raised once, and stays until closed.
  const notice = page.locator('.notice', { hasText: 'The instrument is at Fault' })
  await expect(notice).toHaveCount(1)
  await expect(notice).toContainText('stage: in alarm')

  await run(server.url, 'stage/home', null)
  await expect(indicator(page)).toHaveAttribute('data-level', /^(ok|degraded)$/)
  await expect(
    page.locator('.notice', { hasText: /The instrument is (OK again|Degraded)/ }).first(),
  ).toBeVisible()

  // Both kept in the history, newest first, the Fault once; and read as the panel opens.
  await indicator(page).click()
  await expect(history(page).filter({ hasText: 'at Fault' })).toHaveCount(1)
  await expect(history(page).first()).toContainText(/The instrument is (OK again|Degraded)/)
  await expect(indicator(page)).toHaveAccessibleName(/, no new notices$/)
  await expect(panel(page).locator('[data-subsystem="stage"]')).toHaveAttribute('data-level', 'ok')
})

test("a server's refusal is raised in its words, once, and kept in the history", async ({
  page,
}) => {
  await page.goto('/#/dev/things/camera')
  const start = page.locator('[data-action="start_streaming"]')
  for (let n = 0; n < 2; n += 1) await start.getByRole('button', { name: 'Run' }).click()
  await expect(start.locator('output')).toHaveText(/^Failed: busy: /)
  const said = (await start.locator('output').textContent())?.replace(/^Failed: /, '') ?? ''
  const notice = page.locator('.notice.failure')
  await expect(notice).toHaveCount(1)
  await expect(notice).toContainText(said)
  await page.locator('[data-action="stop_streaming"]').getByRole('button', { name: 'Run' }).click()

  await page.goto('/#/control')
  await indicator(page).click()
  await expect(history(page).filter({ hasText: said })).toHaveCount(1)
  await expect(history(page).filter({ hasText: said })).toHaveAttribute('data-level', 'failure')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the status panel passes axe in ${scheme}, at Fault, with notices`, async ({
    page,
    server,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/')
    await expect(indicator(page)).toHaveAttribute('data-level', /^(ok|degraded)$/)
    await alarm(server.url)
    await expect(indicator(page)).toHaveAttribute('data-level', 'fault')
    // A notice unread: its count shows, and is in the indicator's name as it shows (WCAG 2.5.3).
    await expect(indicator(page).locator('.unread')).toBeVisible()
    expect(await axeFaults(page, 'nav')).toEqual([])
    await indicator(page).click()
    await expect(panel(page).locator('[data-subsystem="stage"]')).toHaveAttribute(
      'data-level',
      'fault',
    )
    await expect(history(page)).not.toHaveCount(0)
    expect(await axeFaults(page)).toEqual([])
    // Under the pointer, the indicator's icon on its own ground.
    await indicator(page).hover()
    expect(await axeFaults(page, 'nav')).toEqual([])
  })
}
