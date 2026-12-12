// Covers: src/api/preview/, src/features/live/, src/host/visibility.ts, src/app/ControlTab.vue
// The live view in Chromium (P4.05a), against a real server's simulated camera: frames drawn and
// acknowledged, all but the two the server may have in flight; a hidden page's session closed on
// the server, and opened again when it shows, and closed as the tab is left; a long exposure
// stale only until its frames' gap is known; and axe on the view with frames, in both themes.
// Drawn with WebGL2, the same picture as the 2D canvas where WebGL2 is refused, each read from
// the screen; a lost context made again, and the next frame drawn; Start and Stop (P4.05a′).
// Zoomed by the wheel about the pointer and by the keys, panned by dragging, the region shown
// asked for and its frames at its resolution, and the frame's pixels squares past one to one
// (P4.05b). An ROI moved by the keys, and its statistics the server's for its region; the
// crosshair and the ROI following the frame as it is zoomed and panned; and axe on the toolbar
// and the handles (P4.05b′).

import type { Page } from '@playwright/test'
import { toDevice, toFrame, type View } from '../src/features/live/view.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

// In order, in one worker: each spec's debug server renders its frames on every core, and eleven
// of them streaming side by side starve each other's camera, which then drops its frames
// (P4.05b). One at a time, the file takes about as long as the rest of the suite.
test.describe.configure({ mode: 'default' })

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
  readonly params: { readonly roi: Region | null }
}

/** A region of the frame, its pixels. */
interface Region {
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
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

/** The region the view asks for; undefined while it asks for the whole frame. */
async function region(page: Page): Promise<Region | undefined> {
  const said = await live(page).getAttribute('data-region')
  return said === null || said === 'whole' ? undefined : (JSON.parse(said) as Region)
}

/** Device pixels a frame pixel. */
const zoom = async (page: Page) => Number(await live(page).getAttribute('data-zoom'))

/** The ROI, the frame's pixels; undefined while it is off. */
async function roi(page: Page): Promise<Region | undefined> {
  const said = await live(page).getAttribute('data-roi')
  return said === null ? undefined : (JSON.parse(said) as Region)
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
  // Zoomed in, the camera stopped: each draws its last frame, of the whole slide, through the
  // view, its part of the image where the view says (P4.05b).
  await act(server.url, '/camera/stop_streaming')
  for (const one of [page, refused]) {
    await expect(live(one).getByRole('status')).toHaveText('The camera is stopped.')
    const fit = await zoom(one)
    await live(one).locator('canvas').focus()
    for (let i = 0; i < 4; i += 1) await one.keyboard.press('+')
    await expect.poll(() => zoom(one)).toBeCloseTo(fit * 1.25 ** 4, 9)
  }
  const [glZoomed, flatZoomed] = [await cells(page), await cells(refused)]
  expect(Math.max(...glZoomed) - Math.min(...glZoomed), 'a picture, not a blank').toBeGreaterThan(
    10,
  )
  const zoomedApart =
    glZoomed.reduce((sum, one, i) => sum + Math.abs(one - flatZoomed[i]!), 0) / glZoomed.length
  expect(zoomedApart, `${glZoomed.join(' ')}\n${flatZoomed.join(' ')}`).toBeLessThan(2.5)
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

test('zooms by the wheel about the pointer, pans by dragging, and fits and shows one to one by the keys', async ({
  page,
  server,
}) => {
  await streaming(page, server.url)
  const canvas = live(page).locator('canvas')
  await expect(live(page)).toHaveAttribute('data-frame', /^\d+×\d+$/)
  const [frameWidth] = (await live(page).getAttribute('data-frame'))!.split('×').map(Number)
  const width = Number(await canvas.getAttribute('width'))
  const box = (await canvas.boundingBox())!
  const fit = await zoom(page)
  expect(await region(page)).toBeUndefined()
  // Three notches over the canvas's right quarter: zoomed about it, which stays put.
  await page.mouse.move(box.x + box.width * 0.75, box.y + box.height / 2)
  await page.mouse.wheel(0, -300)
  await expect.poll(() => zoom(page)).toBeCloseTo(fit * 1.25 ** 3, 6)
  const close = await zoom(page)
  const right = (await region(page))!
  // The frame's point under the pointer, from the middle a quarter of the canvas, before and after.
  const centre = frameWidth! / 2 + (width / 4) * (1 / fit - 1 / close)
  expect(Math.abs(right.x + right.width / 2 - centre)).toBeLessThanOrEqual(1)
  // Dragged 100 CSS pixels to the left: the frame moves with it, the region to its right.
  await page.mouse.down()
  await page.mouse.move(box.x + box.width * 0.75 - 100, box.y + box.height / 2, { steps: 5 })
  await page.mouse.up()
  const step = (100 * (width / box.width)) / close
  await expect
    .poll(async () => (await region(page))!.x - right.x)
    .toBeGreaterThanOrEqual(Math.floor(step) - 1)
  expect((await region(page))!.x - right.x).toBeLessThanOrEqual(Math.ceil(step) + 1)
  // Dragged from near the canvas's right edge to 300 CSS pixels past it: the pointer is the
  // view's until it is let go, wherever it goes.
  const dragged = (await region(page))!
  await page.mouse.move(box.x + box.width - 20, box.y + box.height / 2)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width + 280, box.y + box.height / 2, { steps: 10 })
  await page.mouse.up()
  const past = (300 * (width / box.width)) / close
  expect(dragged.x - past, 'room to pan, not held at the edge').toBeGreaterThan(0)
  await expect
    .poll(async () => dragged.x - (await region(page))!.x)
    .toBeGreaterThanOrEqual(Math.floor(past) - 1)
  expect(dragged.x - (await region(page))!.x).toBeLessThanOrEqual(Math.ceil(past) + 1)
  // The keys, on the focused view. The spec's small frame is fitted past one to one already, so
  // one to one fits it.
  await canvas.focus()
  await page.keyboard.press('1')
  await expect.poll(() => zoom(page)).toBeCloseTo(Math.max(1, fit), 9)
  await page.keyboard.press('+')
  await page.keyboard.press('0')
  await expect.poll(() => zoom(page)).toBeCloseTo(fit, 9)
  expect(await region(page)).toBeUndefined()
  await page.keyboard.press('+')
  await expect.poll(() => zoom(page)).toBeCloseTo(fit * 1.25, 9)
  await page.keyboard.press('-')
  await expect.poll(() => zoom(page)).toBeCloseTo(fit, 9)
  await act(server.url, '/camera/stop_streaming')
})

test('zoomed in, asks for the region shown, and its frames come at its resolution', async ({
  page,
  server,
}) => {
  await streaming(page, server.url)
  const fit = await zoom(page)
  await live(page).locator('canvas').focus()
  // Past one to one: the region has fewer pixels than the view, and comes at its own.
  for (let i = 0; i < 3; i += 1) await page.keyboard.press('+')
  await expect.poll(() => zoom(page)).toBeCloseTo(fit * 1.25 ** 3, 9)
  expect(await zoom(page)).toBeGreaterThan(1)
  const asked = (await region(page))!
  expect(asked.width).toBeLessThan(Number(await live(page).locator('canvas').getAttribute('width')))
  await expect
    .poll(async () => (await sessions(server.url))[0]?.params.roi, { timeout: 10_000 })
    .toEqual(asked)
  await expect(live(page).locator('.numbers')).toContainText(
    `${asked.width} × ${asked.height}, quality`,
    { timeout: 15_000 },
  )
  await act(server.url, '/camera/stop_streaming')
})

test("past one to one, draws the frame's pixels as squares", async ({ page, server }) => {
  await streaming(page, server.url)
  await expect(live(page)).toHaveAttribute('data-renderer', 'webgl2')
  const fit = await zoom(page)
  await live(page).locator('canvas').focus()
  for (let i = 0; i < 4; i += 1) await page.keyboard.press('+')
  await expect.poll(() => zoom(page)).toBeCloseTo(fit * 1.25 ** 4, 9)
  expect(await zoom(page)).toBeGreaterThan(3)
  // The canvas's own buffer, as each frame is drawn: along every 16th row, each run of one
  // colour, but those at the row's ends, and how many runs. Squares over 3 device pixels across
  // leave none shorter than 3; smoothing leaves runs of 1 wherever the slide has texture. A
  // blank buffer has no runs at all, and would pass.
  await live(page).evaluate((view) => {
    const canvas = view.querySelector('canvas')!
    const reads: { least: number; runs: number }[] = []
    Object.assign(window, { reads })
    new MutationObserver(() => {
      const copy = new OffscreenCanvas(canvas.width, canvas.height)
      const context = copy.getContext('2d')!
      context.drawImage(canvas, 0, 0)
      const { data } = context.getImageData(0, 0, canvas.width, canvas.height)
      let least = Infinity
      let all = 0
      for (let y = 8; y < canvas.height; y += 16) {
        const runs: number[] = []
        let run = 1
        for (let x = 1; x < canvas.width; x += 1) {
          const [a, b] = [4 * (y * canvas.width + x), 4 * (y * canvas.width + x - 1)]
          const same =
            data[a] === data[b] && data[a + 1] === data[b + 1] && data[a + 2] === data[b + 2]
          if (same) run += 1
          else {
            runs.push(run)
            run = 1
          }
        }
        for (const length of runs.slice(1)) least = Math.min(least, length)
        all += runs.length
      }
      reads.push({ least, runs: all })
    }).observe(view, { attributeFilter: ['data-drawn'] })
  })
  const reads = () =>
    page.evaluate(() =>
      (window as unknown as { reads: { least: number; runs: number }[] }).reads.slice(),
    )
  await expect.poll(async () => (await reads()).length, { timeout: 30_000 }).toBeGreaterThan(2)
  for (const read of (await reads()).slice(1)) {
    expect(read.runs, 'a picture, not a blank').toBeGreaterThan(200)
    expect(read.least).toBeGreaterThanOrEqual(3)
  }
  await act(server.url, '/camera/stop_streaming')
})

/** A colour's statistics in a region, as the server works them out. */
interface ChannelStats {
  readonly mean: number
  readonly std: number
  readonly min: number
  readonly max: number
}

/** The live statistics, as much of them as the specs read. */
interface Statistics {
  readonly seq: number
  readonly region: Region
  readonly roi: readonly ChannelStats[]
  readonly full_scale: number
  readonly mask: readonly number[]
  readonly saturated: readonly boolean[]
  readonly row: number
  readonly column: number
  readonly row_profile: readonly (readonly number[])[]
  readonly column_profile: readonly (readonly number[])[]
}

const statistics = async (url: string) =>
  (await (await fetch(`${url}/preview/statistics`)).json()) as Statistics

/** The server's last statistics, once no more come: the camera stopped. */
async function settled(url: string) {
  let seen = -1
  await expect
    .poll(
      async () => {
        const now = (await statistics(url)).seq
        const still = now === seen
        seen = now
        return still
      },
      { intervals: [300] },
    )
    .toBe(true)
  return statistics(url)
}

test("an ROI moved by the keys: its statistics are the server's for its region", async ({
  page,
  server,
}) => {
  await streaming(page, server.url)
  const roiSwitch = page.getByRole('button', { name: 'ROI', exact: true })
  await roiSwitch.focus()
  await page.keyboard.press('Enter')
  await expect(roiSwitch).toHaveAttribute('aria-pressed', 'true')
  const placed = (await roi(page))!
  // Its statistics shown, the view keeps its size as they go with each move, and come again.
  const table = page.locator('.statistics')
  await expect(table).toHaveAttribute('data-statistics', 'shown', { timeout: 10_000 })
  await live(page)
    .locator('canvas')
    .evaluate((canvas) => {
      const sizes: string[] = []
      Object.assign(window, { sizes })
      new ResizeObserver(() => sizes.push(`${canvas.clientWidth}×${canvas.clientHeight}`)).observe(
        canvas,
      )
    })
  // From the view, Tab reaches the ROI, then its corners.
  await live(page).locator('canvas').focus()
  await page.keyboard.press('Tab')
  await expect(page.locator(':focus')).toHaveAttribute('data-overlay', 'roi')
  await page.keyboard.press('Shift+ArrowLeft')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('Tab')
  await expect(page.locator(':focus')).toHaveAttribute('data-corner', 'top-left')
  await page.keyboard.press('Shift+ArrowRight')
  const moved = { x: placed.x, y: placed.y - 1, width: placed.width - 10, height: placed.height }
  expect(await roi(page)).toEqual(moved)
  // The server works out that region's statistics, and the view shows them.
  await expect(table).toHaveAttribute('data-statistics', 'shown', { timeout: 10_000 })
  const sizes = await page.evaluate(() => (window as unknown as { sizes: string[] }).sizes)
  expect(new Set(sizes).size, sizes.join(', ')).toBe(1)
  const told = (await (await fetch(`${server.url}/preview/statistics_region`)).json()) as unknown
  expect(told).toEqual({ roi: moved, row: null, column: null })
  // The camera stopped, the last statistics stay; the view's, cell by cell, are the server's.
  await act(server.url, '/camera/stop_streaming')
  const last = await settled(server.url)
  await expect(table).toHaveAttribute('data-seq', String(last.seq))
  expect(last.region).toEqual(moved)
  const cells = await table
    .locator('tbody tr')
    .evaluateAll((rows) =>
      rows.map((row) =>
        [...(row as HTMLTableRowElement).cells].map((cell) => cell.textContent!.trim()),
      ),
    )
  expect(cells).toEqual(
    last.roi.map((c, i) => [
      ['Red', 'Green', 'Blue'][i],
      c.mean.toFixed(1),
      c.std.toFixed(1),
      String(c.min),
      String(c.max),
    ]),
  )
})

test('the crosshair and the ROI follow the frame as it is zoomed and panned', async ({
  page,
  server,
}) => {
  await streaming(page, server.url)
  await page.getByRole('button', { name: 'Crosshair' }).click()
  await page.getByRole('button', { name: 'ROI', exact: true }).click()
  const placed = (await roi(page))!
  /** Where the crosshair's centre and the ROI are on the screen, CSS pixels, against where the
   * view's transform puts the frame's centre and the ROI. */
  const where = async () => {
    const read = await live(page).evaluate((view) => {
      const canvas = view.querySelector('canvas')!
      const box = canvas.getBoundingClientRect()
      const [across, down] = [...view.querySelectorAll('[data-overlay="crosshair"] line.line')]
      const handle = view.querySelector('[data-overlay="roi"]')!.getBoundingClientRect()
      return {
        frame: view.dataset.frame!.split('×').map(Number),
        centre: view.dataset.centre!.split(',').map(Number),
        scale: Number(view.dataset.zoom),
        canvas: [canvas.width, canvas.height],
        box: [box.x, box.y, box.width, box.height],
        cross: [
          down!.getBoundingClientRect().x + down!.getBoundingClientRect().width / 2,
          across!.getBoundingClientRect().y + across!.getBoundingClientRect().height / 2,
        ],
        roi: [handle.x, handle.y, handle.width, handle.height],
      }
    })
    const [fw, fh] = read.frame as [number, number]
    const [cw, ch] = read.canvas as [number, number]
    const [bx, by, bw, bh] = read.box as [number, number, number, number]
    const view: View = {
      frame: { width: fw, height: fh },
      canvas: { width: cw, height: ch },
      scale: read.scale,
      centre: { x: read.centre[0]!, y: read.centre[1]! },
      fitted: false,
    }
    const css = (p: { x: number; y: number }) => [bx + (p.x * bw) / cw, by + (p.y * bh) / ch]
    const [ex, ey] = css(toDevice(view, { x: fw / 2, y: fh / 2 }))
    const [rx, ry] = css(toDevice(view, placed))
    const [rr, rb] = css(
      toDevice(view, { x: placed.x + placed.width, y: placed.y + placed.height }),
    )
    return {
      cross: [read.cross[0]! - ex!, read.cross[1]! - ey!],
      roi: [
        read.roi[0]! - rx!,
        read.roi[1]! - ry!,
        read.roi[2]! - (rr! - rx!),
        read.roi[3]! - (rb! - ry!),
      ],
    }
  }
  const within = (off: { cross: number[]; roi: number[] }, step: string) => {
    for (const d of [...off.cross, ...off.roi]) expect(Math.abs(d), step).toBeLessThan(1)
  }
  within(await where(), 'fitted')
  // Zoomed about a point off the middle, then panned: the ROI, the frame's pixels, unchanged.
  const box = (await live(page).locator('canvas').boundingBox())!
  await page.mouse.move(box.x + box.width * 0.3, box.y + box.height * 0.4)
  await page.mouse.wheel(0, -300)
  await expect.poll(() => region(page)).toBeDefined()
  within(await where(), 'zoomed')
  await page.mouse.move(box.x + 20, box.y + box.height - 20)
  await page.mouse.down()
  await page.mouse.move(box.x + 140, box.y + box.height - 100, { steps: 4 })
  await page.mouse.up()
  within(await where(), 'panned')
  expect(await roi(page)).toEqual(placed)
})

/** The view's transform as the page has it, and where a device pixel of its canvas is on the
 * screen. */
async function placement(page: Page) {
  const read = await live(page).evaluate((view) => {
    const canvas = view.querySelector('canvas')!
    const box = canvas.getBoundingClientRect()
    return {
      frame: view.dataset.frame!.split('×').map(Number),
      centre: view.dataset.centre!.split(',').map(Number),
      scale: Number(view.dataset.zoom),
      canvas: [canvas.width, canvas.height],
      box: [box.x, box.y, box.width, box.height],
    }
  })
  const [fw, fh] = read.frame as [number, number]
  const [cw, ch] = read.canvas as [number, number]
  const [bx, by, bw, bh] = read.box as [number, number, number, number]
  const view: View = {
    frame: { width: fw, height: fh },
    canvas: { width: cw, height: ch },
    scale: read.scale,
    centre: { x: read.centre[0]!, y: read.centre[1]! },
    fitted: false,
  }
  return {
    view,
    /** The screen's point, CSS pixels, as the canvas's device pixel. */
    device: (x: number, y: number) => ({ x: ((x - bx) * cw) / bw, y: ((y - by) * ch) / bh }),
  }
}

/** An SVG polyline's or path's numbers, in order. */
const numbers = (text: string | null) => (text ?? '').match(/-?[\d.]+/g)!.map(Number)

test("the profiles are the server's through the point a click picks; they and saturation follow a zoom and a pan", async ({
  page,
  server,
}) => {
  // Exposed long enough that the bare glass saturates.
  const exposure = (await (await fetch(`${server.url}/camera/exposure`)).json()) as number
  const put = await fetch(`${server.url}/camera/exposure`, {
    method: 'PUT',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(exposure * 4),
  })
  expect(put.status).toBe(201)
  await streaming(page, server.url)
  // Switched from the keyboard: under load, the debug camera's notice of dropped frames can cover
  // the toolbar's right end.
  for (const name of ['Saturation', 'Profiles'])
    await page.getByRole('button', { name, exact: true }).press('Enter')
  const profiles = live(page).locator('[data-overlay="profiles"]')
  await expect(profiles).toHaveAttribute('data-profiles', 'shown', { timeout: 10_000 })
  // A click on the frame picks the point.
  const box = (await live(page).locator('canvas').boundingBox())!
  const click = { x: box.x + box.width * 0.3, y: box.y + box.height * 0.6 }
  const before = await placement(page)
  const at = toFrame(before.view, before.device(click.x, click.y))
  const picked = { x: Math.floor(at.x), y: Math.floor(at.y) }
  await page.mouse.click(click.x, click.y)
  await expect(live(page)).toHaveAttribute('data-point', `${picked.x},${picked.y}`)
  await expect
    .poll(async () => (await fetch(`${server.url}/preview/statistics_region`)).json())
    .toEqual({ roi: null, row: picked.y, column: picked.x })
  await expect(profiles).toHaveAttribute('data-row', String(picked.y))
  await expect(profiles).toHaveAttribute('data-profiles', 'shown', { timeout: 10_000 })
  // The camera stopped, the last statistics stay; those drawn are the server's, point by point.
  await act(server.url, '/camera/stop_streaming')
  const last = await settled(server.url)
  expect([last.row, last.column]).toEqual([picked.y, picked.x])
  await expect(profiles).toHaveAttribute('data-seq', String(last.seq))
  const { view } = before
  const band = Math.min(view.canvas.width, view.canvas.height) * 0.2
  const share = (value: number) => Math.min(1, value / last.full_scale)
  for (const [c, colour] of ['red', 'green', 'blue'].entries()) {
    const graph = async (which: string) =>
      numbers(
        await profiles
          .locator(`polyline[data-profile="${which}"][data-colour="${colour}"]`)
          .getAttribute('points'),
      )
    const row = last.row_profile[c]!.flatMap((value, k) => [
      toDevice(view, { x: 2 * k + 1, y: 0 }).x,
      view.canvas.height - share(value) * band,
    ])
    const column = last.column_profile[c]!.flatMap((value, k) => [
      view.canvas.width - share(value) * band,
      toDevice(view, { x: 0, y: 2 * k + 1 }).y,
    ])
    for (const [drawn, server] of [
      [await graph('row'), row],
      [await graph('column'), column],
    ] as const) {
      expect(drawn).toHaveLength(server.length)
      expect(
        drawn.every((value, i) => Math.abs(value - server[i]!) < 0.01),
        colour,
      ).toBe(true)
    }
  }
  // The saturated cells, as the server's mask has them: the glass saturates.
  const [across, down] = last.mask as [number, number]
  const runs = last.saturated.filter((on, i) => on && (i % across === 0 || !last.saturated[i - 1]))
  expect(runs.length).toBeGreaterThan(0)
  const saturation = live(page).locator('[data-overlay="saturation"]')
  await expect(saturation).toHaveAttribute('data-cells', String(runs.length))
  const first = last.saturated.indexOf(true)
  const cell = {
    x: Math.ceil(((first % across) * view.frame.width) / across),
    y: Math.ceil((Math.floor(first / across) * view.frame.height) / down),
  }
  // Zoomed about a point off the middle, then panned: each where the transform now puts it.
  await page.mouse.move(box.x + box.width * 0.7, box.y + box.height * 0.4)
  await page.mouse.wheel(0, -300)
  await page.mouse.move(box.x + box.width * 0.5, box.y + box.height * 0.5)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width * 0.4, box.y + box.height * 0.45, { steps: 4 })
  await page.mouse.up()
  const after = await placement(page)
  expect(after.view.scale).toBeGreaterThan(view.scale * 1.9)
  const through = toDevice(after.view, { x: picked.x + 0.5, y: picked.y + 0.5 })
  const lines = await profiles
    .locator('line.line')
    .evaluateAll((all) =>
      all.map((line) => ['x1', 'y1', 'x2', 'y2'].map((name) => Number(line.getAttribute(name)))),
    )
  expect(Math.abs(lines[0]![1]! - through.y)).toBeLessThan(0.01)
  expect(Math.abs(lines[1]![0]! - through.x)).toBeLessThan(0.01)
  const corner = toDevice(after.view, cell)
  const path = numbers(await saturation.locator('path').getAttribute('d'))
  expect(Math.abs(path[0]! - Math.round(corner.x * 100) / 100)).toBeLessThan(0.01)
  expect(Math.abs(path[1]! - Math.round(corner.y * 100) / 100)).toBeLessThan(0.01)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the live view with frames passes axe in ${scheme}`, async ({ page, server }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await streaming(page, server.url)
    // Zoomed in, the view focused.
    await live(page).locator('canvas').focus()
    await page.keyboard.press('+')
    await expect.poll(() => region(page)).toBeDefined()
    expect(await axeFaults(page)).toEqual([])
    // Its overlays on, their statistics shown, and the ROI's handle focused.
    await page.getByRole('button', { name: 'Crosshair' }).click()
    await page.getByRole('button', { name: 'ROI', exact: true }).click()
    await expect(page.locator('.statistics')).toHaveAttribute('data-statistics', 'shown', {
      timeout: 10_000,
    })
    await page.locator('[data-overlay="roi"]').focus()
    expect(await axeFaults(page)).toEqual([])
    // Those that read the statistics on too: the histogram's panel drawn, the point focused.
    // From the keyboard, as a notice may cover the toolbar's right end.
    for (const name of ['Histogram', 'Saturation', 'Profiles'])
      await page.getByRole('button', { name, exact: true }).press('Enter')
    await expect(page.locator('[data-overlay="histogram"] polyline')).toHaveCount(3, {
      timeout: 10_000,
    })
    await page.locator('[data-overlay="point"]').focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
