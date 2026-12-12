// Covers: src/features/live/scale.ts, src/features/live/LiveScale.vue,
// src/features/live/LiveView.vue, src/app/strings/
// The live view in µm in Chromium (P4.06c′), against a real server's simulated instrument: a
// frame pixel's size, nominal, with the scale bar and the cursor's place following it, rescaled
// at once as the objective changes and as the mode bins; once the pixel's size is calibrated on
// the simulator, the calibration's, read again as its job ends, within 0.5 % of the simulator's
// truth; and the view passing axe with its scale bar, in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

/** Property `name` of `thing`, as the server has it. */
const read = async <T>(url: string, thing: string, name: string): Promise<T> =>
  (await (await fetch(`${url}/${thing}/${name}`)).json()) as T

/** Writes property `name` of `thing`. */
async function write(url: string, thing: string, name: string, value: unknown) {
  const written = await fetch(`${url}/${thing}/${name}`, {
    method: 'PUT',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(value),
  })
  expect(written.ok, `${thing}.${name}`).toBe(true)
}

interface Mode {
  id: number
  width: number
  pixel_um: number
}
const live = (page: Page) => page.locator('.live')
const reading = (page: Page, name: string) => page.locator(`[data-reading="${name}"] dd`)

/** The frame pixel's size the page shows, µm; NaN for none. */
const shown = async (page: Page) => Number(await live(page).getAttribute('data-pixel'))

/** A frame pixel's size, from a sensor pixel at the sample of `sensor` µm, in the server's mode
 * and binning now: binned by the mode as the first mode's width over its own. */
async function frame(url: string, sensor: number) {
  const { modes } = await read<{ modes: Mode[] }>(url, 'camera', 'capabilities')
  const config = await read<{ mode: number; binning: { x: number } }>(url, 'camera', 'configured')
  const mode = modes.find((m) => m.id === config.mode)!
  return ((sensor * modes[0]!.width) / mode.width) * config.binning.x
}

/** Nominally: the first mode's pitch over the objective's magnification, so binned. */
async function nominal(url: string) {
  const { modes } = await read<{ modes: Mode[] }>(url, 'camera', 'capabilities')
  const { magnification } = await read<{ magnification: number }>(url, 'objective', 'current')
  return frame(url, modes[0]!.pixel_um / magnification)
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

/** The scale bar's length, µm, and its width on the page, CSS pixels. */
async function bar(page: Page) {
  const scale = live(page).locator('.scale')
  const length = Number(await scale.getAttribute('data-length'))
  const width = (await scale.locator('.bar').boundingBox())!.width
  return { length, width }
}

test('a frame pixel nominal: the scale bar and the cursor in µm, rescaled at once as the objective changes and as the mode bins', async ({
  page,
  server,
}) => {
  await started(page)
  // The server starts with 20x fitted.
  const twenty = await nominal(server.url)
  await expect.poll(() => shown(page)).toBeCloseTo(twenty, 9)
  await expect(live(page)).toHaveAttribute('data-nominal', 'true')
  await expect(reading(page, 'pixel')).toContainText('µm, nominal')
  await expect(live(page).locator('.scale')).toContainText('µm, nominal')
  // The bar is its length in µm across, at the zoom's CSS pixels a frame pixel, and 60 or more.
  const zoom = Number(await live(page).getAttribute('data-zoom'))
  const at = await bar(page)
  expect(at.width).toBeGreaterThanOrEqual(60)
  expect(at.width).toBeCloseTo((at.length / twenty) * zoom, 0)
  // The cursor over the canvas's middle: the frame's middle, under a pixel from it.
  const box = (await live(page).locator('canvas').boundingBox())!
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await expect(reading(page, 'cursor')).toContainText('µm from the middle')
  const [dx, dy] = /: (-?[\d.]+), (-?[\d.]+) µm/
    .exec(await reading(page, 'cursor').innerText())!
    .slice(1)
    .map(Number)
  expect(Math.abs(dx!)).toBeLessThanOrEqual(twenty)
  expect(Math.abs(dy!)).toBeLessThanOrEqual(twenty)

  // 10x fitted by another program: each µm doubles, at once.
  await write(server.url, 'objective', 'fitted', '10x')
  await expect.poll(() => shown(page), { timeout: 2_000 }).toBeCloseTo(2 * twenty, 9)
  await expect.poll(async () => (await bar(page)).length).toBe(at.length * 2)
  await expect(reading(page, 'cursor')).toContainText('µm from the middle')

  // The whole sensor, then binned 3 × 3 by the mode: three times the whole sensor's.
  const { modes } = await read<{ modes: Mode[] }>(server.url, 'camera', 'capabilities')
  await write(server.url, 'camera', 'mode', modes[0]!.id)
  const whole = await nominal(server.url)
  await expect.poll(() => shown(page)).toBeCloseTo(whole, 9)
  const binned = modes.find((m) => Math.round(modes[0]!.width / m.width) === 3)!
  await write(server.url, 'camera', 'mode', binned.id)
  await expect.poll(() => shown(page)).toBeCloseTo((whole * modes[0]!.width) / binned.width, 9)
  expect(await nominal(server.url)).toBeCloseTo((whole * modes[0]!.width) / binned.width, 9)

  // None fitted: no µm, and no bar.
  await act(new Api(server.url), '/objective/remove', null)
  await expect(reading(page, 'pixel')).toHaveText('—')
  await expect(live(page).locator('.scale')).toHaveCount(0)
})

test("calibrated on the simulator: the calibration's frame pixel, read again as its job ends, within 0.5 % of the truth", async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await started(page)
  await expect(live(page)).toHaveAttribute('data-nominal', 'true')
  const job = (await act(api, '/calibration/pixel_size', {})) as { id: string }
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state, {
      timeout: 60_000,
    })
    .toBe('succeeded')
  // Read again as the job ended, with nothing else to say so.
  await expect(live(page)).toHaveAttribute('data-nominal', 'false', { timeout: 5_000 })
  await expect(reading(page, 'pixel')).toContainText('µm, calibrated')
  await expect(live(page).locator('.scale')).not.toContainText('nominal')
  const truths = await read<{ objectives: { name: string; pixel_um: number }[] }>(
    server.url,
    'simulation',
    'truths',
  )
  const truth = truths.objectives.find((o) => o.name === '20x')!.pixel_um
  const expected = await frame(server.url, truth)
  expect(Math.abs((await shown(page)) / expected - 1)).toBeLessThan(0.005)
  // Nominal, the magnification's own error, 0.6 %, is in it.
  expect(Math.abs((await nominal(server.url)) / expected - 1)).toBeGreaterThan(0.005)

  // 10x has no calibration: nominal again.
  await write(server.url, 'objective', 'fitted', '10x')
  await expect(live(page)).toHaveAttribute('data-nominal', 'true')
  await expect.poll(() => shown(page)).toBeCloseTo(await nominal(server.url), 9)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the view with its scale bar passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await started(page)
    await expect(live(page).locator('.scale')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
