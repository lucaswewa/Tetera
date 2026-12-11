// Covers: src/api/preview/, src/features/live/, src/host/visibility.ts, src/app/ControlTab.vue
// The live view in Chromium (P4.05a), against a real server's simulated camera: frames drawn and
// acknowledged, all but the two the server may have in flight; a hidden page's session closed on
// the server, and opened again when it shows, and closed as the tab is left; stale once the
// stream stops; and axe on the view with frames, in both themes.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

/** Runs action `path` on the server at `url`, to its end. */
async function act(url: string, path: string) {
  const posted = await fetch(`${url}${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: 'null',
  })
  let invocation = (await posted.json()) as { status: string; href: string }
  while (!['completed', 'error', 'cancelled'].includes(invocation.status)) {
    await new Promise((done) => setTimeout(done, 50))
    invocation = (await (await fetch(invocation.href)).json()) as typeof invocation
  }
  expect(invocation.status).toBe('completed')
}

/** The previews open on the server. */
interface Session {
  readonly sent: number
  readonly in_flight: number
}
const sessions = async (url: string) =>
  (await (await fetch(`${url}/preview/sessions`)).json()) as Session[]

const live = (page: Page) => page.locator('.live')
const drawn = async (page: Page) => Number(await live(page).getAttribute('data-drawn'))

/** The page shown or hidden, as the browser says it when its tab is. */
const show = (page: Page, state: 'visible' | 'hidden') =>
  page.evaluate((now) => {
    Object.defineProperty(document, 'visibilityState', { value: now, configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
  }, state)

/** The camera streaming, and the Control tab open with frames drawn. */
async function streaming(page: Page, url: string, frames = 3) {
  await act(url, '/camera/start_streaming')
  await page.goto('/#/control')
  await expect.poll(() => drawn(page), { timeout: 30_000 }).toBeGreaterThanOrEqual(frames)
}

test('draws the frames and acknowledges them: all but those the server has in flight', async ({
  page,
  server,
}) => {
  await streaming(page, server.url, 10)
  await act(server.url, '/camera/stop_streaming')
  await expect(live(page)).toHaveAttribute('data-stale', 'true', { timeout: 10_000 })
  const [session] = await sessions(server.url)
  const shown = await drawn(page)
  expect(session!.sent - shown, `${session!.sent} sent, ${shown} drawn`).toBeLessThanOrEqual(2)
  expect(session!.in_flight).toBe(0)
  expect(await live(page).getAttribute('data-replaced')).toBe('0')
  // The canvas the size of its box in device pixels, and the frame on it.
  const [box, canvas] = await live(page)
    .locator('canvas')
    .evaluate((c: HTMLCanvasElement) => [c.getBoundingClientRect(), [c.width, c.height]] as const)
  expect(canvas).toEqual([Math.round(box.width), Math.round(box.height)])
  await expect(live(page).locator('.numbers')).toContainText(/Exposure to acknowledgement\d+ ms/)
})

test('a hidden page closes its session on the server, opens it again when shown, and leaving the tab closes it', async ({
  page,
  server,
}) => {
  await streaming(page, server.url)
  expect(await sessions(server.url)).toHaveLength(1)
  await show(page, 'hidden')
  await expect.poll(async () => (await sessions(server.url)).length).toBe(0)
  const before = await drawn(page)
  await show(page, 'visible')
  await expect.poll(async () => (await sessions(server.url)).length).toBe(1)
  await expect.poll(() => drawn(page), { timeout: 30_000 }).toBeGreaterThan(before)
  await page.getByRole('link', { name: 'Scan' }).click()
  await expect.poll(async () => (await sessions(server.url)).length).toBe(0)
})

test('says the stream is stale once it stops, and that frames are not coming before any', async ({
  page,
  server,
}) => {
  await page.goto('/#/control')
  await expect(live(page).getByRole('status')).toHaveText(
    'Waiting for frames: is the camera streaming?',
  )
  await act(server.url, '/camera/start_streaming')
  await expect.poll(() => drawn(page), { timeout: 30_000 }).toBeGreaterThan(0)
  await expect(live(page).getByRole('status')).toHaveCount(0)
  await act(server.url, '/camera/stop_streaming')
  await expect(live(page).getByRole('status')).toHaveText(
    'No new frame for a while: the stream has stopped, or is slow.',
    { timeout: 10_000 },
  )
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the live view with frames passes axe in ${scheme}`, async ({ page, server }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await streaming(page, server.url)
    expect(await axeFaults(page)).toEqual([])
  })
}
