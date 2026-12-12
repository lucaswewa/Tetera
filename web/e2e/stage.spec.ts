// Covers: src/features/stage/, src/app/ControlTab.vue, src/app/strings/, src/ui/NumberField.vue
// The stage panel in Chromium (P4.06b), against a real server's simulated stage, at real time
// and real distances: *Move to* arrives, the position counting to it; Halt stops a long move on
// its way; a move while a scan runs is refused at the panel, naming the scan; an alarm shown in
// the stage's words, and cleared by Home; Halt in view in a short window; and the pane, the
// alarm in it, passing axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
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
