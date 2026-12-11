// Covers: src/api/preview/, src/features/live/, src/host/visibility.ts, src/app/ControlTab.vue
// The live view in Chromium (P4.05a), against a real server's simulated camera: frames drawn and
// acknowledged, all but the two the server may have in flight; a hidden page's session closed on
// the server, and opened again when it shows, and closed as the tab is left; a long exposure
// stale only until its frames' gap is known; and axe on the view with frames, in both themes.
// Drawn with WebGL2, the same picture as the 2D canvas where WebGL2 is refused, each read from
// the screen; a lost context made again, and the next frame drawn; Start and Stop (P4.05a′).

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

/** How many colours the canvas shows on the screen, in a sample of its pixels: a few for a
 * view with nothing drawn, its background and its corners' edge; hundreds for the simulator's
 * slide. Read in a page of its own, as the
 * app's rules forbid what it reads them with. */
async function colours(page: Page): Promise<number> {
  const png = await live(page).locator('canvas').screenshot()
  const reader = await page.context().newPage()
  try {
    return await reader.evaluate(async (data) => {
      const image = await createImageBitmap(
        await (await fetch(`data:image/png;base64,${data}`)).blob(),
      )
      const canvas = new OffscreenCanvas(image.width, image.height)
      const context = canvas.getContext('2d')!
      context.drawImage(image, 0, 0)
      const pixels = context.getImageData(0, 0, image.width, image.height).data
      const seen = new Set<number>()
      for (let i = 0; i < pixels.length; i += 4 * 31)
        seen.add((pixels[i]! << 16) | (pixels[i + 1]! << 8) | pixels[i + 2]!)
      return seen.size
    }, png.toString('base64'))
  } finally {
    await reader.close()
  }
}

/** The canvas on the screen as 16 × 12 cells, each its mean brightness, 0 to 255, row by row
 * from the top. Read in a page of its own. */
async function cells(page: Page): Promise<number[]> {
  const png = await live(page).locator('canvas').screenshot()
  const reader = await page.context().newPage()
  try {
    return await reader.evaluate(async (data) => {
      const image = await createImageBitmap(
        await (await fetch(`data:image/png;base64,${data}`)).blob(),
      )
      const canvas = new OffscreenCanvas(16, 12)
      const context = canvas.getContext('2d')!
      context.imageSmoothingQuality = 'high'
      context.drawImage(image, 0, 0, 16, 12)
      const pixels = context.getImageData(0, 0, 16, 12).data
      const out: number[] = []
      for (let i = 0; i < pixels.length; i += 4)
        out.push(Math.round((pixels[i]! + pixels[i + 1]! + pixels[i + 2]!) / 3))
      return out
    }, png.toString('base64'))
  } finally {
    await reader.close()
  }
}

/** Whether the camera streams, as the server says. */
const cameraStreams = async (url: string) =>
  (await (await fetch(`${url}/camera/streaming`)).json()) as boolean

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

test('a long exposure: its frames said late only until their gap is known', async ({
  page,
  server,
}) => {
  // 3.5 s a frame: past the 2 s a view waits before it says one is late, by enough that a first
  // frame late on a loaded computer still leaves the second's gap over 2 s.
  const set = await fetch(`${server.url}/camera/exposure`, {
    method: 'PUT',
    headers: { 'content-type': 'application/json' },
    body: '3500',
  })
  expect(set.ok).toBe(true)
  await page.goto('/#/control')
  await live(page).waitFor()
  // Each change of the view's count, staleness or words, as it happens: the words that say a frame
  // is late show for half a second, which a polled assertion may miss on a loaded computer.
  await live(page).evaluate((view) => {
    const seen: string[] = []
    Object.assign(window, { seen })
    new MutationObserver(() => {
      const said = view.querySelector('[role="status"]')?.textContent?.trim() ?? ''
      const one = `${view.dataset.drawn}|${view.dataset.stale}|${said}`
      if (seen.at(-1) !== one) seen.push(one)
    }).observe(view, {
      attributeFilter: ['data-drawn', 'data-stale'],
      subtree: true,
      childList: true,
      characterData: true,
    })
  })
  await act(server.url, '/camera/start_streaming')
  // The third frame comes once the gap is known, and isn't late.
  await expect.poll(() => drawn(page), { timeout: 30_000 }).toBeGreaterThanOrEqual(3)
  const seen = await page.evaluate(() => (window as unknown as { seen: string[] }).seen)
  const changes = seen.map((one) => one.split('|'))
  const late = new Set(changes.filter(([, stale]) => stale === 'true').map(([count]) => count))
  expect([...late], seen.join(', ')).toEqual(['0', '1'])
  const said = changes
    .map(([, , words]) => words!)
    .filter((words, i, all) => words !== '' && words !== all[i - 1])
  expect(said.slice(said.indexOf('Waiting for the first frame.')), seen.join(', ')).toEqual([
    'Waiting for the first frame.',
    'No new frame for a while: the stream has stopped, or is slow.',
  ])
  await act(server.url, '/camera/stop_streaming')
})

test('draws with WebGL2, on the screen; and again once a lost context is made again', async ({
  page,
  server,
}) => {
  await streaming(page, server.url)
  await expect(live(page)).toHaveAttribute('data-renderer', 'webgl2')
  expect(await colours(page)).toBeGreaterThan(100)
  // The canvas's own buffer, read as each frame is drawn, in the same task: the screen may keep
  // showing a frame its canvas no longer holds.
  await live(page).evaluate((view) => {
    const canvas = view.querySelector('canvas')!
    const held: number[] = []
    Object.assign(window, { held })
    new MutationObserver(() => {
      const copy = new OffscreenCanvas(canvas.width, canvas.height)
      const context = copy.getContext('2d')!
      context.drawImage(canvas, 0, 0)
      const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data
      const seen = new Set<number>()
      for (let i = 0; i < pixels.length; i += 4 * 31)
        seen.add((pixels[i]! << 16) | (pixels[i + 1]! << 8) | pixels[i + 2]!)
      held.push(seen.size)
    }).observe(view, { attributeFilter: ['data-drawn'] })
  })
  const held = () => page.evaluate(() => (window as unknown as { held: number[] }).held.slice())
  await expect.poll(async () => (await held()).length, { timeout: 30_000 }).toBeGreaterThan(0)
  expect((await held()).at(-1)).toBeGreaterThan(100)
  await live(page)
    .locator('canvas')
    .evaluate((canvas: HTMLCanvasElement) => {
      const lose = canvas.getContext('webgl2')!.getExtension('WEBGL_lose_context')!
      Object.assign(window, { lose })
      lose.loseContext()
    })
  // Frames still come while it is lost, drawn on nothing.
  const lost = (await held()).length
  await expect
    .poll(async () => (await held()).length, { timeout: 30_000 })
    .toBeGreaterThan(lost + 1)
  expect((await held()).at(-1)).toBeLessThan(10)
  await page.evaluate(() =>
    (window as unknown as { lose: WEBGL_lose_context }).lose.restoreContext(),
  )
  const back = (await held()).length
  await expect
    .poll(async () => (await held()).length, { timeout: 30_000 })
    .toBeGreaterThan(back + 1)
  expect((await held()).at(-1)).toBeGreaterThan(100)
  await expect.poll(() => colours(page)).toBeGreaterThan(100)
})

test('draws with WebGL2 what the 2D canvas draws where WebGL2 is refused: the same picture', async ({
  page,
  server,
}) => {
  const refused = await page.context().newPage()
  await refused.addInitScript(() => {
    const given = HTMLCanvasElement.prototype.getContext
    HTMLCanvasElement.prototype.getContext = function (
      this: HTMLCanvasElement,
      kind: string,
      ...rest: unknown[]
    ) {
      return kind === 'webgl2' ? null : given.call(this, kind, ...(rest as []))
    } as typeof given
  })
  await streaming(page, server.url)
  await refused.goto('/#/control')
  await expect.poll(() => drawn(refused), { timeout: 30_000 }).toBeGreaterThanOrEqual(3)
  await expect(live(page)).toHaveAttribute('data-renderer', 'webgl2')
  await expect(live(refused)).toHaveAttribute('data-renderer', '2d')
  // The slide stands still: frames of it differ only by their noise, which the cells average.
  const [gl, flat] = [await cells(page), await cells(refused)]
  // The slide is pale: its cells from 232 to 255, where a blank view is all one.
  expect(Math.max(...gl) - Math.min(...gl), 'a picture, not a blank').toBeGreaterThan(10)
  const apart = gl.reduce((sum, one, i) => sum + Math.abs(one - flat[i]!), 0) / gl.length
  // Up to 1.2 apart on two frames of the slide, ten runs on eight workers; 3.9 flipped, 7.4 in a
  // quarter of the view.
  expect(apart, `${gl.join(' ')}\n${flat.join(' ')}`).toBeLessThan(2.5)
  await refused.close()
})

test('Start and Stop start and stop the camera, as it says', async ({ page, server }) => {
  await page.goto('/#/control')
  await expect(live(page).getByRole('status')).toHaveText('The camera is stopped.')
  await page.getByRole('button', { name: 'Start' }).click()
  await expect(page.getByRole('button', { name: 'Stop' })).toBeEnabled()
  expect(await cameraStreams(server.url)).toBe(true)
  await expect.poll(() => drawn(page), { timeout: 30_000 }).toBeGreaterThan(0)
  await expect(live(page).getByRole('status')).toHaveCount(0)
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(page.getByRole('button', { name: 'Start' })).toBeEnabled()
  expect(await cameraStreams(server.url)).toBe(false)
  await expect(live(page).getByRole('status')).toHaveText('The camera is stopped.')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the live view with frames passes axe in ${scheme}`, async ({ page, server }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await streaming(page, server.url)
    expect(await axeFaults(page)).toEqual([])
  })
}
