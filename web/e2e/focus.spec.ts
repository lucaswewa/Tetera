// Covers: src/features/focus/, src/app/ControlTab.vue, src/ui/focus.ts, src/ui/ticks.ts
// Autofocus from the Control tab in Chromium (P4.07b′), against a real server's simulated
// instrument: from 5 µm out, the stage left within a depth of field of where the simulator's
// section is in focus, the curve drawn as the server has it, peaking there, and the range said in
// µm; over bare glass, none found, why, and the stage back where it was; one started elsewhere
// followed and cancelled; one halted by Escape, cancelled too (P4.07b″); and the panel passing axe
// in both themes, its numbers open.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

/** Where the section is in focus, µm: its lower face at 1000, as configured, and its middle, 2 µm
 * up, at the stage's start. */
const TRUTH = 1002

type Found = NonNullable<components['schemas']['autofocus_last_value']>

const panel = (page: Page) => page.locator('[data-panel="autofocus"]')
const start = (page: Page) => panel(page).getByRole('button', { name: 'Autofocus' })
const last = async (url: string) =>
  (await (await fetch(`${url}/autofocus/last`)).json()) as Found | null
const height = async (url: string) =>
  ((await (await fetch(`${url}/stage/position`)).json()) as { z: number }).z

/** The Control tab with the stage at `z`, and autofocus run there to its end. */
async function focused(page: Page, url: string, z: number) {
  await act(new Api(url), '/stage/move_to', { x: 2000, y: 2000, z })
  await page.goto('/#/control')
  await expect(start(page)).toBeEnabled({ timeout: 20_000 })
  await start(page).click()
  await expect(panel(page).locator('[data-found]')).not.toBeEmpty({ timeout: 60_000 })
  await expect(start(page)).toBeEnabled()
}

test('from 5 µm out, autofocus leaves the stage within a depth of field of the truth, and draws its curve', async ({
  page,
  server,
}) => {
  await focused(page, server.url, TRUTH + 5)
  const found = (await last(server.url))!
  const z = found.focus.z!
  expect(Math.abs(z - TRUTH)).toBeLessThan(found.focus.depth_of_field)
  expect(Math.abs((await height(server.url)) - z)).toBeLessThan(0.5)
  const way = `${(found.focus.start - z).toFixed(1)} µm below where it started`
  await expect(panel(page).locator('[data-found]')).toHaveText(
    `The last to finish found focus at ${z.toFixed(1)} µm with 20x, ${way}.`,
  )
  await expect(panel(page).locator('[data-focus] text')).toHaveText(`Focus ${z.toFixed(1)} µm`)
  const reach = (8 * found.focus.depth_of_field).toFixed(1)
  await expect(panel(page)).toContainText(`With 20x, ${reach} µm each side of the stage`)
  // Each place measured is a point, and the highest of them is nearest the focus marked.
  await expect(panel(page).locator('[data-curve] circle')).toHaveCount(found.focus.curve.length + 2)
  const drawn = await panel(page)
    .locator('[role="img"] circle')
    .evaluateAll((all) =>
      all.map((c) => [Number(c.getAttribute('cx')), Number(c.getAttribute('cy'))] as const),
    )
  const [top] = [...drawn].sort((a, b) => a[1] - b[1])
  const marked = /^M([\d.]+)/.exec((await panel(page).locator('path.focus').getAttribute('d'))!)![1]
  expect(Math.abs(top![0] - Number(marked))).toBeLessThan(12)
})

test('over bare glass none is found, the panel says why, and the stage is back where it was', async ({
  page,
  server,
}) => {
  await act(new Api(server.url), '/simulation/unload', null)
  await focused(page, server.url, 1010)
  expect((await last(server.url))!.focus.z).toBe(null)
  const said = panel(page).locator('[data-found]')
  await expect(said).toContainText('The last to finish found no focus: the curve is flat')
  await expect(said).toContainText('The stage went back to 1010.0 µm.')
  expect(Math.abs((await height(server.url)) - 1010)).toBeLessThan(0.5)
  await expect(panel(page).locator('[data-curve]')).toBeVisible()
  await expect(panel(page).locator('[data-focus]')).toHaveCount(0)
})

test('one started elsewhere is followed, and cancelled from the panel', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await page.goto('/#/control')
  await expect(start(page)).toBeEnabled({ timeout: 20_000 })
  const { id } = (await act(api, '/autofocus/autofocus', {})) as { id: string }
  await expect(panel(page).locator('[data-running]')).toContainText('sweep')
  await expect(start(page)).toBeDisabled()
  await panel(page).getByRole('button', { name: 'Cancel' }).click()
  await expect(panel(page).locator('[data-running]')).toHaveCount(0, { timeout: 20_000 })
  await expect(start(page)).toBeEnabled()
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id })) as { state: string }).state)
    .toBe('cancelled')
  expect(await last(server.url)).toBe(null)
})

test('Escape in a sweep stops the stage and the autofocus, and the stage stays where it stopped', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/stage/move_to', { x: 2000, y: 2000, z: TRUTH + 5 })
  await page.goto('/#/control')
  await expect(start(page)).toBeEnabled({ timeout: 20_000 })
  await start(page).click()
  await expect(panel(page).locator('[data-running]')).toContainText('sweep')
  await expect(page.locator('[data-held]')).toContainText('Halt stops the stage, and cancels')
  await page.keyboard.press('Escape')
  await expect(panel(page).locator('[data-running]')).toHaveCount(0, { timeout: 20_000 })
  // Its own notice, found by its words: the status may say something too (the clock, the disk).
  await expect(
    page.locator('.notice', { hasText: 'The job autofocus was cancelled.' }),
  ).toBeVisible()
  expect(await last(server.url)).toBe(null)
  // In the sweep, short of the focus it would have ended at, and no job left to move it.
  expect(await (await fetch(`${server.url}/jobs/active`)).json()).toEqual([])
  await expect(page.locator('[data-panel="stage"]')).toContainText('Still')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the autofocus panel passes axe in ${scheme}, its curve drawn, and as another runs`, async ({
    page,
    server,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await focused(page, server.url, 1004)
    await panel(page).getByText("The curve's numbers").click()
    await expect(panel(page).getByRole('table')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
    await start(page).press('Enter')
    await expect(panel(page).locator('[data-running]')).toBeVisible()
    await expect(panel(page)).toBeFocused()
    expect(await axeFaults(page)).toEqual([])
  })
}
