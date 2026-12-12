// Covers: src/api/calibration.ts, src/features/live/scale.ts, src/features/live/LiveView.vue,
// src/features/stage/, src/app/strings/
// Centring by double-click and the arrows as the image shows them, in Chromium (P4.06c″), against
// a real server's simulated instrument: without a calibration, a double-click says one is needed
// and moves nothing, and the pad's ways are the stage's; with the pixel's size calibrated on the
// simulator, a double-click in a binned mode moves the stage by the point's offset as the
// simulator's truths have it, its pixel and its camera's turn; and the arrows step along the
// image's rows and columns, as the calibration has them, and held, jog along the stage's axis
// nearest. The simulated stage reports where it was sent, so its own error isn't in these.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { expect, test } from './fixtures.ts'

interface Place {
  x: number
  y: number
}

/** Property `name` of `thing`, as the server has it. */
const read = async <T>(url: string, thing: string, name: string): Promise<T> =>
  (await (await fetch(`${url}/${thing}/${name}`)).json()) as T

const live = (page: Page) => page.locator('.live')
const way = (page: Page, name: string) => page.locator(`[data-pad] [data-way="${name}"]`)

/** The stage, still: where it is. */
async function still(url: string): Promise<Place> {
  await expect.poll(() => read(url, 'stage', 'state'), { timeout: 10_000 }).toBe('idle')
  return read(url, 'stage', 'position')
}

/** The Control tab, the live view started and drawing. */
async function started(page: Page) {
  await page.goto('/#/control')
  const start = live(page).getByRole('button', { name: 'Start' })
  await expect(start).toBeEnabled({ timeout: 20_000 })
  await start.click()
  await expect
    .poll(async () => Number(await live(page).getAttribute('data-drawn')))
    .toBeGreaterThan(2)
}

/** The pixel's size calibrated on the simulator, and the page showing it. */
async function calibrated(page: Page, url: string) {
  const api = new Api(url)
  const job = (await act(api, '/calibration/pixel_size', {})) as { id: string }
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state, {
      timeout: 60_000,
    })
    .toBe('succeeded')
  await expect(live(page)).toHaveAttribute('data-nominal', 'false')
}

/** The stage's move for an offset of `across` and `down` sensor pixels, as the simulator has it. */
async function truly(url: string, across: number, down: number): Promise<Place> {
  const report = await read<{
    truths: { mounting_angle_deg: number }
    objectives: { name: string; pixel_um: number }[]
  }>(url, 'simulation', 'truths')
  const pixel = report.objectives.find((o) => o.name === '20x')!.pixel_um
  const turn = (report.truths.mounting_angle_deg * Math.PI) / 180
  const [cos, sin] = [Math.cos(turn) * pixel, Math.sin(turn) * pixel]
  return { x: cos * across - sin * down, y: sin * across + cos * down }
}

/** Double-clicks the canvas's point (`x`, `y`), each a part of its size: the frame's point under
 * it, from its middle, in frame pixels. */
async function double(page: Page, x: number, y: number): Promise<Place> {
  const box = (await live(page).locator('canvas').boundingBox())!
  await page.mouse.dblclick(box.x + x * box.width, box.y + y * box.height)
  const zoom = Number(await live(page).getAttribute('data-zoom'))
  const dense = await page.evaluate(() => devicePixelRatio)
  return {
    x: ((x - 0.5) * box.width * dense) / zoom,
    y: ((y - 0.5) * box.height * dense) / zoom,
  }
}

test('without a calibration, a double-click says one is needed and moves nothing', async ({
  page,
  server,
}) => {
  await started(page)
  const before = await still(server.url)
  await double(page, 0.7, 0.4)
  await expect(page.getByText(/^Warning: A double-click centres a point once/)).toBeVisible()
  expect(await still(server.url)).toEqual(before)
  await expect(way(page, 'x+')).toHaveAccessibleName('+x')
})

test("calibrated, a double-click in a binned mode centres the point, within the calibration's error", async ({
  page,
  server,
}) => {
  await started(page)
  await calibrated(page, server.url)
  const { modes } = await read<{ modes: { id: number; width: number }[] }>(
    server.url,
    'camera',
    'capabilities',
  )
  const { mode } = await read<{ mode: number }>(server.url, 'camera', 'configured')
  const binned = modes[0]!.width / modes.find((m) => m.id === mode)!.width
  expect(binned, "the mode's binning").toBe(2)
  for (const [x, y] of [
    [0.8, 0.35],
    [0.3, 0.6],
  ] as const) {
    const from = await still(server.url)
    const off = await double(page, x, y)
    const to = await truly(server.url, off.x * binned, off.y * binned)
    // Without the binning it would be half of this: far outside the calibration's error.
    expect(Math.hypot(to.x, to.y), 'the move').toBeGreaterThan(20)
    await expect
      .poll(async () => {
        const at = await read<Place>(server.url, 'stage', 'position')
        return Math.hypot(at.x - from.x - to.x, at.y - from.y - to.y)
      })
      .toBeLessThan(1.5)
  }
})

test("calibrated, the arrows step along the image's rows and columns, and jog along the axis nearest", async ({
  page,
  server,
}) => {
  await started(page)
  await calibrated(page, server.url)
  await expect(way(page, 'x+')).toHaveAccessibleName('Right in the image')
  // The calibration's own matrix: its turn is off the simulator's by half a degree or so, its
  // moves as short as this server's sensor is small. Steps of 1 mm, so a turn of 0.6° takes one
  // 10 µm across the stage's axis.
  const { geometry } = await read<{ geometry: { camera_to_stage: number[][] } }>(
    server.url,
    'calibration',
    'current',
  )
  const [[a, b], [c, d]] = geometry.camera_to_stage as [[number, number], [number, number]]
  await page.locator('[data-steps="xy"]').getByText('1,000', { exact: true }).click()
  await page.getByRole('heading', { level: 1 }).click()
  for (const [key, along] of [
    ['ArrowRight', { x: a, y: c }],
    ['ArrowUp', { x: -b, y: -d }],
  ] as const) {
    const from = await still(server.url)
    const per = 1_000 / Math.hypot(along.x, along.y)
    await page.keyboard.press(key)
    await expect
      .poll(async () => {
        const at = await read<Place>(server.url, 'stage', 'position')
        return Math.hypot(at.x - from.x - along.x * per, at.y - from.y - along.y * per)
      }, key)
      .toBeLessThan(0.5)
  }
  // Held, up in the image: the stage's −y alone.
  const from = await still(server.url)
  await page.keyboard.down('ArrowUp')
  await expect
    .poll(async () => (await read<Place>(server.url, 'stage', 'position')).y)
    .toBeLessThan(from.y - 200)
  await page.keyboard.up('ArrowUp')
  expect((await still(server.url)).x).toBe(from.x)
})
