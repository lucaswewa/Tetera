// Covers: src/features/stage/, src/app/ControlTab.vue, src/app/strings/, src/ui/NumberField.vue,
// src/ui/NoticeRegion.vue
// The stage panel in Chromium (P4.06b, P4.06b′), against a real server's simulated stage, at real
// time and real distances: *Move to* arrives, the position counting to it; Halt stops a long move
// on its way, and so does Escape; a move while a scan runs is refused at the panel, naming the
// scan; an alarm shown in the stage's words, and cleared by Home; Halt in view in a short window;
// a pressed button steps; the pad reached by keyboard; a held arrow jogs past the server's hold
// and stops on release; a page closed mid-jog leaves the stage still within half a second; and
// the pane, in alarm and with the pad focused, passing axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { JOG_HOLD_MS } from '../src/features/stage/press.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

interface Position {
  x: number
  y: number
  z: number
}

/** Property `name` of the stage, as the server has it. */
const stage = async (url: string, name: string): Promise<unknown> =>
  (await fetch(`${url}/stage/${name}`)).json()

const position = async (url: string) => (await stage(url, 'position')) as Position

/** The stage panel. */
const panel = (page: Page) => page.locator('[data-panel="stage"]')

/** The panel's shown coordinate along `axis`. */
const shown = (page: Page, axis: string) => panel(page).locator(`[data-axis="${axis}"] dd`)

/** The Control tab, its stage panel showing where the stage is. */
async function control(page: Page) {
  await page.goto('/#/control')
  await expect(shown(page, 'x')).toHaveText(/\d/, { timeout: 20_000 })
}

/** Types the target `to` into Move to, and moves. */
async function moveTo(page: Page, to: Partial<Position>) {
  for (const [axis, value] of Object.entries(to)) {
    const input = panel(page).locator(`[data-field="target.${axis}"] input`)
    await input.fill(String(value))
    await input.press('Enter')
  }
  await panel(page).getByRole('button', { name: 'Move', exact: true }).click()
}

test('Move to arrives, the position counting to it', async ({ page, server }) => {
  await control(page)
  await expect(shown(page, 'x')).toHaveText('2000.0')
  await moveTo(page, { x: 4_500, y: 3_000 })
  await expect(panel(page).locator('[data-state] dd')).toHaveText('Moving')
  await expect(panel(page).locator('[data-state] dd')).toHaveText('Still', { timeout: 20_000 })
  const at = await position(server.url)
  // Within the stage's own error: a few µm of backlash and draw.
  expect(Math.abs(at.x - 4_500)).toBeLessThan(5)
  expect(Math.abs(at.y - 3_000)).toBeLessThan(5)
  await expect(shown(page, 'x')).toHaveText(at.x.toFixed(1))
  await expect(shown(page, 'y')).toHaveText(at.y.toFixed(1))
  await expect(panel(page).getByRole('button', { name: 'Move', exact: true })).toBeEnabled()
})

test('Halt stops a long move on its way', async ({ page, server }) => {
  await control(page)
  // 58 mm at 5 mm/s: about 12 s, if nothing stops it.
  await moveTo(page, { x: 60_000 })
  await expect.poll(async () => (await position(server.url)).x).toBeGreaterThan(4_000)
  await page.getByRole('button', { name: 'Halt' }).click()
  await expect.poll(() => stage(server.url, 'state'), { timeout: 5_000 }).toBe('idle')
  const stopped = (await position(server.url)).x
  expect(stopped).toBeLessThan(60_000 - 10_000)
  // Still, where it stopped, and the move asked for has ended.
  await expect(panel(page).getByRole('button', { name: 'Move', exact: true })).toBeEnabled()
  expect((await position(server.url)).x).toBe(stopped)
  await expect(shown(page, 'x')).toHaveText(stopped.toFixed(1))
})

test('a move while a scan runs is refused at the panel, naming the scan', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'stage' })
  await control(page)
  const job = (await act(api, '/scan/scan', {
    project: 'stage',
    name: 'held',
    pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
  })) as { id: string }
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state)
    .toBe('running')
  await moveTo(page, { x: 3_000 })
  const refused = panel(page).getByRole('alert')
  await expect(refused).toContainText(job.id, { timeout: 10_000 })
  await expect(refused).toContainText('scan')
  await act(api, '/jobs/cancel', { id: job.id })
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state, {
      timeout: 40_000,
    })
    .toBe('cancelled')
  // The scan gone, the move is taken, and the refusal goes.
  await panel(page).getByRole('button', { name: 'Move', exact: true }).click()
  await expect
    .poll(async () => (await position(server.url)).x, { timeout: 20_000 })
    .toBeCloseTo(3_000, -1)
  await expect(refused).toHaveCount(0)
})

test("an alarm is shown in the stage's words, and Home clears it", async ({ page, server }) => {
  await control(page)
  await act(new Api(server.url), '/simulation/inject', { imperfection: 'stage_alarm' })
  const alarm = panel(page).locator('[data-alarm]')
  await expect(alarm).toContainText('an alarm stopped the stage', { timeout: 10_000 })
  await expect(panel(page).getByRole('button', { name: 'Move', exact: true })).toBeDisabled()
  await alarm.getByRole('button', { name: 'Home' }).click()
  // The alarm goes as homing begins; the stage then comes to rest at home.
  await expect(alarm).toHaveCount(0, { timeout: 10_000 })
  await expect(panel(page).locator('[data-state] dd')).toHaveText('Still', { timeout: 30_000 })
  expect(await position(server.url)).toEqual({ x: 0, y: 0, z: 0 })
  await expect(shown(page, 'x')).toHaveText('0.0')
  await expect(panel(page).getByRole('button', { name: 'Move', exact: true })).toBeEnabled()
})

test('Halt stays in view in a short window, the pane at its top', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 600 })
  await control(page)
  await page.locator('.pane').evaluate((pane) => pane.scrollTo(0, 0))
  await expect(page.getByRole('button', { name: 'Halt' })).toBeInViewport()
  // The pane scrolls: Move is below its foot.
  await expect(panel(page).getByRole('button', { name: 'Move', exact: true })).not.toBeInViewport()
})

test('a control reached by Tab is never under Halt, in a short window', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 600 })
  await control(page)
  const halt = page.getByRole('button', { name: 'Halt' })
  const top = (await page.locator('[data-halt]').boundingBox())!.y
  let reached = 0
  for (let n = 0; n < 80; n++) {
    await page.keyboard.press('Tab')
    const at = await page.evaluate(() => {
      const focused = document.activeElement
      if (focused === null || focused.closest('.pane') === null) return undefined
      const box = focused.getBoundingClientRect()
      return { bottom: box.bottom, what: focused.outerHTML.slice(0, 80) }
    })
    if (at === undefined) continue
    if (await halt.evaluate((b) => b === document.activeElement)) break
    reached += 1
    expect(at.bottom, at.what).toBeLessThanOrEqual(top)
  }
  // The camera's controls, the pad's, the steps, Move to's and the speed's.
  expect(reached).toBeGreaterThan(15)
  // Halt down to the pane's foot, nothing showing beneath it, the pane at its top and its end.
  const pane = (await page.locator('.pane').boundingBox())!
  for (const to of [0, 100_000]) {
    await page.locator('.pane').evaluate((p, y) => p.scrollTo(0, y), to)
    const below = await page.evaluate(
      ({ x, y }) => document.elementFromPoint(x, y)?.closest('[data-halt]') !== null,
      { x: pane.x + pane.width / 2, y: pane.y + pane.height - 4 },
    )
    expect(below, `the pane's foot is Halt's, scrolled to ${to}`).toBe(true)
  }
})

/** The step pad. */
const pad = (page: Page) => panel(page).locator('[data-pad]')

test('a pressed button steps by the step chosen, along its axis and way', async ({
  page,
  server,
}) => {
  await control(page)
  const from = await position(server.url)
  await pad(page).getByRole('button', { name: '+x', exact: true }).click()
  await expect.poll(async () => (await position(server.url)).x).toBeGreaterThan(from.x + 95)
  await expect.poll(() => stage(server.url, 'state')).toBe('idle')
  await pad(page).locator('[data-steps="z"]').getByText('50', { exact: true }).click()
  await pad(page).getByRole('button', { name: /^−z/ }).click()
  await expect.poll(async () => (await position(server.url)).z).toBeLessThan(from.z - 45)
  await expect.poll(() => stage(server.url, 'state')).toBe('idle')
  const at = await position(server.url)
  // Within the stage's own error: a few µm of backlash and draw.
  expect(Math.abs(at.x - (from.x + 100))).toBeLessThan(5)
  expect(Math.abs(at.y - from.y)).toBeLessThan(5)
  expect(Math.abs(at.z - (from.z - 50))).toBeLessThan(5)
})

test('the pad is reached by keyboard: Enter steps, and the arrows and Space choose a step', async ({
  page,
  server,
}) => {
  await control(page)
  const from = await position(server.url)
  const first = pad(page).locator('[data-way="y+"]')
  for (let n = 0; n < 60 && !(await first.evaluate((b) => b === document.activeElement)); n++)
    await page.keyboard.press('Tab')
  await expect(first).toBeFocused()
  await page.keyboard.press('Enter')
  await expect.poll(async () => (await position(server.url)).y).toBeGreaterThan(from.y + 95)
  await expect.poll(() => stage(server.url, 'state')).toBe('idle')
  // Through the other five, to the step for x and y: 100 chosen; then 1,000.
  for (let n = 0; n < 6; n++) await page.keyboard.press('Tab')
  const steps = pad(page).locator('[data-steps="xy"]')
  await expect(steps.getByText('100', { exact: true })).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await page.keyboard.press('Space')
  await expect(steps.getByText('1,000', { exact: true })).toHaveAttribute('data-state', 'on')
  await page.keyboard.press('Shift+Tab')
  await page.keyboard.press('Shift+Tab')
  await expect(pad(page).locator('[data-way="z+"]')).toBeFocused()
  for (let n = 0; n < 3; n++) await page.keyboard.press('Shift+Tab')
  await expect(pad(page).locator('[data-way="x-"]')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect.poll(async () => (await position(server.url)).x).toBeLessThan(from.x - 995)
  await expect.poll(() => stage(server.url, 'state')).toBe('idle')
})

test("a held arrow jogs, renewed past the server's hold, and stops on release", async ({
  page,
  server,
}) => {
  await control(page)
  const from = (await position(server.url)).x
  await page.keyboard.down('ArrowRight')
  // At 5 mm/s, 6 mm takes 1.2 s of jogging: more than twice the server's hold, so only a jog
  // asked for again gets there.
  await expect
    .poll(async () => (await position(server.url)).x, { timeout: 10_000 })
    .toBeGreaterThan(from + 6_000)
  expect(await stage(server.url, 'state')).toBe('jogging')
  await page.keyboard.up('ArrowRight')
  await expect.poll(() => stage(server.url, 'state'), { timeout: 2_000 }).toBe('idle')
  const stopped = (await position(server.url)).x
  await expect(shown(page, 'x')).toHaveText(stopped.toFixed(1))
  expect((await position(server.url)).x).toBe(stopped)
})

test('Escape halts a long move on its way', async ({ page, server }) => {
  await control(page)
  await moveTo(page, { x: 60_000 })
  await expect.poll(async () => (await position(server.url)).x).toBeGreaterThan(4_000)
  await page.keyboard.press('Escape')
  await expect.poll(() => stage(server.url, 'state'), { timeout: 5_000 }).toBe('idle')
  expect((await position(server.url)).x).toBeLessThan(60_000 - 10_000)
})

test('a page closed mid-jog leaves the stage still within half a second', async ({
  context,
  server,
}) => {
  const page = await context.newPage()
  await control(page)
  const from = (await position(server.url)).y
  await page.keyboard.down('ArrowUp')
  // Held past a renewal.
  await expect
    .poll(async () => (await position(server.url)).y, { timeout: 10_000 })
    .toBeGreaterThan(from + 3_000)
  await page.close()
  const closed = performance.now()
  await expect
    .poll(() => stage(server.url, 'state'), { intervals: [20], timeout: 5_000 })
    .toBe('idle')
  const took = performance.now() - closed
  // Its hold, from the last renewal before the close; and a little for the stage to slow, and
  // the server to say so.
  expect(took).toBeLessThan(JOG_HOLD_MS + 150)
  const stopped = await position(server.url)
  await expect.poll(async () => (await position(server.url)).y).toBe(stopped.y)
})

test("the pad's tooltips cover none of its buttons, each reached by Tab", async ({ page }) => {
  await control(page)
  await pad(page).locator('[data-way="y+"]').focus()
  await page.keyboard.press('Shift+Tab')
  const boxes = await pad(page)
    .locator('[data-way]')
    .evaluateAll((all) => all.map((b) => b.getBoundingClientRect().toJSON() as DOMRect))
  for (const name of ['y+', 'x-', 'x+', 'y-', 'z+', 'z-']) {
    await page.keyboard.press('Tab')
    const button = pad(page).locator(`[data-way="${name}"]`)
    await expect(button).toBeFocused()
    const label = (await button.getAttribute('aria-label'))!
    const box = (await page.locator('.ui-tooltip', { hasText: label }).boundingBox())!
    for (const other of boxes) {
      const apart =
        box.x >= other.right ||
        box.x + box.width <= other.left ||
        box.y >= other.bottom ||
        box.y + box.height <= other.top
      expect(apart, `${name}'s tooltip over a button`).toBe(true)
    }
  }
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the step pad passes axe in ${scheme}, a button and a step focused`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await control(page)
    await pad(page).locator('[data-way="x+"]').focus()
    expect(await axeFaults(page)).toEqual([])
    await pad(page).locator('[data-steps="z"]').getByText('5', { exact: true }).focus()
    expect(await axeFaults(page)).toEqual([])
  })
}

for (const scheme of ['light', 'dark'] as const) {
  test(`the stage panel, in alarm, passes axe in ${scheme}`, async ({ page, server }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await control(page)
    await act(new Api(server.url), '/simulation/inject', { imperfection: 'stage_alarm' })
    await expect(panel(page).locator('[data-alarm]')).toBeVisible({ timeout: 10_000 })
    await panel(page).locator('[data-field="target.x"] input').focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
