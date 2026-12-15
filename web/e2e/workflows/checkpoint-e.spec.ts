// Checkpoint E's workflow (P4.12a): the instrument controlled from the Control tab, from clean
// data, at real distances on the simulator, as a person goes through it, by pointer and then by
// keyboard alone. The live view started; the exposure set, and frames coming at it; *Move to*,
// a step from the pad, a held arrow's jog, and two long moves halted, by *Halt* and by Escape;
// the objective changed and back, the field twice as wide and back; the light dimmed and
// restored; the ROI cropped to and the whole sensor again; the overlays on and off; the pixel's
// size calibrated from the Settings tab's wizard; then a nucleus centred by a double-click, by
// pointer, and by keyboard the pad's arrows stepping along the image instead, as a double-click
// has no key. Its deliberate fault, in the notes: the view's pixel kept as the objective changes.

import type { Page } from '@playwright/test'
import { expect, test } from '../fixtures.ts'
import { online, Person, tabTo, type Way } from './steps.ts'

interface Place {
  x: number
  y: number
}

/** Property `name` of Thing `thing`, as the server has it. */
const read = async <T>(url: string, thing: string, name: string): Promise<T> =>
  (await (await fetch(`${url}/${thing}/${name}`)).json()) as T
const position = (url: string) => read<Place>(url, 'stage', 'position')

const live = (page: Page) => page.locator('.live')
const panel = (page: Page, name: string) => page.locator(`[data-panel="${name}"]`)
const input = (page: Page, panelName: string, name: string) =>
  panel(page, panelName).locator(`[data-field="${name}"] input`)
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const way = (page: Page, name: string) => page.locator(`[data-pad] [data-way="${name}"]`)
const pixel = async (page: Page) => Number(await live(page).getAttribute('data-pixel'))

/** The stage, still: where it is. */
async function still(url: string): Promise<Place> {
  await expect.poll(() => read(url, 'stage', 'state'), { timeout: 30_000 }).toBe('idle')
  return position(url)
}

/** Moves to `to` by the stage panel's *Move to*, and waits for the stage to be still there. */
async function moveTo(person: Person, url: string, to: Place) {
  const { page } = person
  for (const axis of ['x', 'y'] as const)
    await person.type(input(page, 'stage', `target.${axis}`), String(to[axis]), true)
  await person.press(panel(page, 'stage').getByRole('button', { name: 'Move', exact: true }))
  // There, within the stage's own error: a few µm of backlash and draw; then still.
  await expect
    .poll(
      async () => {
        const at = await position(url)
        return Math.max(Math.abs(at.x - to.x), Math.abs(at.y - to.y))
      },
      { timeout: 30_000 },
    )
    .toBeLessThan(5)
  const at = await still(url)
  await expect(panel(page, 'stage').locator('[data-state] dd')).toHaveText('Still')
  await expect(panel(page, 'stage').locator('[data-axis="x"] dd')).toHaveText(at.x.toFixed(1))
}

/** Starts a long move along x, 58 mm at 5 mm/s, and waits until it is under way. */
async function longMove(person: Person, url: string) {
  const { page } = person
  const from = (await position(url)).x
  await person.type(input(page, 'stage', 'target.x'), '60000', true)
  await person.press(panel(page, 'stage').getByRole('button', { name: 'Move', exact: true }))
  await expect.poll(async () => (await position(url)).x).toBeGreaterThan(from + 2_000)
}

/** The stage halted on its way: still, well short of the long move's end. */
async function halted(url: string) {
  await expect.poll(() => read(url, 'stage', 'state'), { timeout: 5_000 }).toBe('idle')
  expect((await position(url)).x).toBeLessThan(60_000 - 10_000)
}

/** The stage's move for an offset of `across` and `down` sensor pixels, as the simulator has it. */
async function truly(url: string, across: number, down: number): Promise<Place> {
  const report = await read<{
    truths: { mounting_angle_deg: number }
    objectives: { name: string; pixel_um: number }[]
  }>(url, 'simulation', 'truths')
  const size = report.objectives.find((o) => o.name === '20x')!.pixel_um
  const turn = (report.truths.mounting_angle_deg * Math.PI) / 180
  const [cos, sin] = [Math.cos(turn) * size, Math.sin(turn) * size]
  return { x: cos * across - sin * down, y: sin * across + cos * down }
}

/** Double-clicks the canvas's point (`x`, `y`), each a part of its size: the sensor's offset of
 * the point under it from the middle, in sensor pixels, the mode binning by `binned`. */
async function double(page: Page, x: number, y: number, binned: number): Promise<Place> {
  const box = (await live(page).locator('canvas').boundingBox())!
  await page.mouse.dblclick(box.x + x * box.width, box.y + y * box.height)
  const zoom = Number(await live(page).getAttribute('data-zoom'))
  const dense = await page.evaluate(() => devicePixelRatio)
  return {
    x: (((x - 0.5) * box.width * dense) / zoom) * binned,
    y: (((y - 0.5) * box.height * dense) / zoom) * binned,
  }
}

async function walk(page: Page, url: string, way_: Way) {
  const person = new Person(page, way_)
  await page.goto('/#/control')
  await online(page)
  await expect(panel(page, 'stage').locator('[data-axis="x"] dd')).toHaveText('2000.0', {
    timeout: 20_000,
  })

  // The live view started, and drawing.
  await person.press(live(page).getByRole('button', { name: 'Start' }))
  await expect
    .poll(async () => Number(await live(page).getAttribute('data-drawn')), { timeout: 30_000 })
    .toBeGreaterThan(2)

  // The exposure set: the camera takes it, and its frames come at it, still streaming.
  await person.type(input(page, 'camera', 'exposure'), '5', true)
  await expect.poll(() => read(url, 'camera', 'exposure')).toBe(5)
  await expect
    .poll(async () => (await read<{ exposure?: number }>(url, 'camera', 'last_frame')).exposure, {
      timeout: 30_000,
    })
    .toBe(5)
  expect(await read(url, 'camera', 'streaming')).toBe(true)

  // Move to a millimetre on; a step from the pad; a held arrow's jog.
  await moveTo(person, url, { x: 3_000, y: 2_000 })
  let from = await still(url)
  await person.press(way(page, 'x+'))
  await expect.poll(async () => (await position(url)).x - from.x).toBeCloseTo(100, 0)
  from = await still(url)
  await page.keyboard.down('ArrowRight')
  await expect
    .poll(async () => (await position(url)).x, { timeout: 10_000 })
    .toBeGreaterThan(from.x + 1_000)
  expect(await read(url, 'stage', 'state')).toBe('jogging')
  await page.keyboard.up('ArrowRight')
  await expect.poll(() => read(url, 'stage', 'state'), { timeout: 2_000 }).toBe('idle')

  // Two long moves, halted on their way: by Halt, then by Escape.
  await longMove(person, url)
  await person.press(button(page, 'Halt'))
  await halted(url)
  await longMove(person, url)
  await page.keyboard.press('Escape')
  await halted(url)

  // The objective: 10x, the field twice as wide, then 20x again.
  const objective = panel(page, 'objective').getByRole('combobox')
  const at20 = await pixel(page)
  await person.pick(objective, /^10x: /)
  await expect.poll(() => read(url, 'objective', 'fitted')).toBe('10x')
  await expect.poll(async () => (await pixel(page)) / at20).toBeCloseTo(2, 2)
  await person.pick(objective, /^20x: /)
  await expect.poll(() => read(url, 'objective', 'fitted')).toBe('20x')
  await expect.poll(() => pixel(page)).toBeCloseTo(at20, 6)

  // The light dimmed, and brought back.
  const bright = await read<number>(url, 'illumination', 'intensity')
  await person.type(input(page, 'light', 'intensity'), '25', true)
  await expect.poll(() => read(url, 'illumination', 'intensity')).toBe(0.25)
  await person.type(input(page, 'light', 'intensity'), String(bright * 100), true)
  await expect.poll(() => read(url, 'illumination', 'intensity')).toBe(bright)

  // Cropped to the ROI, its middle quarter, and the whole sensor again; a notice that covers
  // a switch closed first, each time.
  await person.closeNotices()
  await person.toggleOn(button(page, 'ROI'))
  await expect(live(page)).toHaveAttribute('data-frame', '456×304')
  await person.press(button(page, 'Crop to ROI'))
  await expect(live(page)).toHaveAttribute('data-frame', '228×152', { timeout: 30_000 })
  await expect
    .poll(() => read(url, 'camera', 'roi'))
    .toEqual({ x: 114, y: 76, width: 228, height: 152 })
  await person.press(button(page, 'Whole sensor'))
  await expect(live(page)).toHaveAttribute('data-frame', '456×304', { timeout: 30_000 })
  await expect.poll(() => read(url, 'camera', 'roi')).toBeNull()
  await person.closeNotices()
  await person.toggleOff(button(page, 'ROI'))

  // The overlays, each on over the picture, then off.
  for (const [name, overlay] of [
    ['Crosshair', 'crosshair'],
    ['Histogram', 'histogram'],
    ['Saturation', 'saturation'],
    ['Profiles', 'profiles'],
  ] as const) {
    await person.closeNotices()
    await person.toggleOn(button(page, name))
    await expect(live(page).locator(`[data-overlay="${overlay}"]`)).toBeVisible()
    await person.closeNotices()
    await person.toggleOff(button(page, name))
    await expect(live(page).locator(`[data-overlay="${overlay}"]`)).toHaveCount(0)
  }

  // Back over tissue, the pixel's size calibrated from the Settings tab's wizard.
  await moveTo(person, url, { x: 2_000, y: 2_000 })
  await person.open('settings')
  const sections = page.getByRole('navigation', { name: 'Sections' })
  await person.press(sections.getByRole('link', { name: 'Calibration' }))
  const wizard = page.locator('[data-calibration]')
  const step = wizard.locator('[data-step="pixel_size"]')
  await person.press(step.getByRole('button'))
  await expect(wizard.locator('[data-shown]')).toHaveAttribute('data-shown', 'pixel_size')
  await person.press(
    wizard.locator('[data-shown]').getByRole('button', { name: 'Run', exact: true }),
  )
  await expect(step.locator('.state')).toHaveText('Done', { timeout: 60_000 })
  await person.open('control')
  await expect(live(page)).toHaveAttribute('data-nominal', 'false', { timeout: 10_000 })
  // The view, made afresh as the tab opened, drawing again, at a zoom of its own.
  await expect
    .poll(async () => Number(await live(page).getAttribute('data-drawn')), { timeout: 30_000 })
    .toBeGreaterThan(2)
  await expect(live(page)).toHaveAttribute('data-zoom', /^\d/)
  await expect(way(page, 'x+')).toHaveAccessibleName('Right in the image')

  if (way_ === 'pointer') {
    // A double-click centres the point under it, through the calibration.
    const { modes } = await read<{ modes: { id: number; width: number }[] }>(
      url,
      'camera',
      'capabilities',
    )
    const { mode } = await read<{ mode: number }>(url, 'camera', 'configured')
    const binned = modes[0]!.width / modes.find((m) => m.id === mode)!.width
    const start = await still(url)
    const off = await double(page, 0.75, 0.35, binned)
    const to = await truly(url, off.x, off.y)
    expect(Math.hypot(to.x, to.y), 'the move').toBeGreaterThan(20)
    await expect
      .poll(async () => {
        const at = await position(url)
        return Math.hypot(at.x - start.x - to.x, at.y - start.y - to.y)
      })
      .toBeLessThan(1.5)
  } else {
    // A double-click has no key: the pad's arrows go by the image instead.
    const { geometry } = await read<{ geometry: { camera_to_stage: number[][] } }>(
      url,
      'calibration',
      'current',
    )
    const [[a], [c]] = geometry.camera_to_stage as [[number, number], [number, number]]
    const start = await still(url)
    await tabTo(page, way(page, 'x+'))
    await page.keyboard.press('Enter')
    const per = 100 / Math.hypot(a, c)
    await expect
      .poll(async () => {
        const at = await position(url)
        return Math.hypot(at.x - start.x - a * per, at.y - start.y - c * per)
      })
      .toBeLessThan(0.5)
  }
}

test('by pointer: the live view, the camera, the stage, the optics, the ROI, the overlays, and centring', async ({
  page,
  server,
}) => {
  await walk(page, server.url, 'pointer')
})

test('by keyboard alone: the same, each control reached by Tab, and the pad by the image for centring', async ({
  page,
  server,
}) => {
  await walk(page, server.url, 'keyboard')
})
