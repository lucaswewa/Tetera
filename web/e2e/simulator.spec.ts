// Covers: src/features/simulator/, src/features/settings/SettingsTab.vue, src/app/SettingsRoute.vue
// The Simulator section in Chromium (P4.11b′), against a real server's simulator: a stage alarm
// injected from it shows in the Control tab's stage panel, and in the section, until the stage
// is homed; the camera's stall, while it streams, shows in the section and in the status, until
// cleared; the sample unloaded and loaded is what the camera captures, and a target put in its
// place is said; and the section passes axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured } from './gallery.ts'

const simulator = (page: Page) => page.locator('[data-simulator]')
const group = (page: Page, name: string) => simulator(page).locator(`[data-group="${name}"]`)
/** What the section says the status says of `part`. */
const said = (page: Page, part: string) => simulator(page).locator(`[data-said="${part}"]`)
const onStage = (page: Page) => simulator(page).locator('[data-on-stage]')

/** The Simulator section, what the status says shown. */
async function section(page: Page) {
  await page.goto('/#/settings/simulator')
  await expect(page.getByRole('heading', { name: 'Simulator', level: 2 })).toBeVisible()
  await expect(said(page, 'stage')).toHaveAttribute('data-level', /^(ok|degraded)$/, {
    timeout: 10_000,
  })
}

/** The bytes of dataset `id`'s thumbnail, a JPEG: few for an even field, many for tissue. */
async function thumbnailBytes(url: string, id: string): Promise<number> {
  const got = await fetch(`${url}/api/v1/datasets/${id}/thumbnail.jpg`)
  expect(got.status).toBe(200)
  return (await got.arrayBuffer()).byteLength
}

test('a stage alarm injected shows in the stage panel and the section, until homed', async ({
  page,
  context,
}) => {
  await section(page)
  await expect(said(page, 'stage')).toHaveAttribute('data-level', 'ok')
  await group(page, 'faults').getByRole('button', { name: 'Inject: The stage in alarm' }).click()
  await expect(group(page, 'faults').getByRole('status')).toHaveText(
    'Injected: The stage in alarm.',
  )
  await expect(said(page, 'stage')).toHaveAttribute('data-level', 'fault', { timeout: 10_000 })
  await expect(said(page, 'stage')).toContainText('in alarm: home it')

  // Where the app shows it: the Control tab's stage panel, in the stage's words, with Home.
  const control = await context.newPage()
  await control.goto('/#/control')
  const alarm = control.locator('[data-panel="stage"] [data-alarm]')
  await expect(alarm).toContainText('an alarm stopped the stage', { timeout: 10_000 })
  await alarm.getByRole('button', { name: 'Home' }).click()
  await expect(alarm).toHaveCount(0, { timeout: 10_000 })
  await expect(said(page, 'stage')).not.toHaveAttribute('data-level', 'fault', { timeout: 30_000 })
})

test("the camera's stall shows in the section and the status while it streams, until cleared", async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await section(page)
  await act(api, '/camera/start_streaming', {})
  await group(page, 'faults').getByRole('button', { name: 'Inject: The camera stalls' }).click()
  await expect(said(page, 'camera')).toHaveAttribute('data-level', 'fault', { timeout: 10_000 })
  await expect(said(page, 'camera')).toContainText('no frame')
  await expect(page.locator('nav .status-indicator')).toHaveAttribute('data-level', 'fault')
  await group(page, 'faults').getByRole('button', { name: 'Clear', exact: true }).click()
  await expect(group(page, 'faults').getByRole('status')).toHaveText(
    "The camera's stall is cleared.",
  )
  await expect(said(page, 'camera')).not.toHaveAttribute('data-level', 'fault', { timeout: 10_000 })
  await act(api, '/camera/stop_streaming', {})
})

test('the sample unloaded and loaded is what the camera captures; a target is said', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Slides' })
  await section(page)
  // The server's configuration starts it with seed 7.
  await expect(onStage(page)).toHaveText('On the stage: seed 7, a section 4 µm thick.')
  const tissue = await thumbnailBytes(server.url, (await captured(api, 'Slides', 'tissue')).id)

  await group(page, 'sample').getByRole('button', { name: 'Unload', exact: true }).click()
  await expect(onStage(page)).toHaveText('No slide on the stage.')
  expect(await (await fetch(`${server.url}/simulation/sample`)).json()).toBeNull()
  const glass = await thumbnailBytes(server.url, (await captured(api, 'Slides', 'glass')).id)
  // The light alone is an even field, which a JPEG holds in fewer bytes than tissue, its header
  // alike: about half.
  expect(glass).toBeLessThan(tissue * 0.75)

  const seed = group(page, 'sample').locator('[data-field="seed"] input')
  await seed.fill('11')
  await seed.press('Enter')
  await group(page, 'sample').getByRole('button', { name: 'Load', exact: true }).click()
  await expect(onStage(page)).toHaveText('On the stage: seed 11, a section 4 µm thick.')
  const again = await thumbnailBytes(server.url, (await captured(api, 'Slides', 'again')).id)
  expect(again).toBeGreaterThan(glass * 1.4)

  // A target in the sample's place, at a place.
  await group(page, 'target').getByRole('combobox', { name: 'Target' }).click()
  await page.getByRole('option', { name: 'colour chart' }).click()
  for (const [axis, value] of [
    ['x', '2500'],
    ['y', '1500'],
  ]) {
    const input = group(page, 'target').locator(`[data-field="${axis}"] input`)
    await input.fill(value!)
    await input.press('Enter')
  }
  await group(page, 'target').getByRole('button', { name: 'Load the target' }).click()
  await expect(onStage(page)).toHaveText(
    "On the stage: the colour chart, in the sample's place, centred at 2500, 1500 µm.",
  )
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Simulator section passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await section(page)
    await group(page, 'faults').getByRole('button', { name: 'Inject: The stage in alarm' }).click()
    await expect(said(page, 'stage')).toHaveAttribute('data-level', 'fault', { timeout: 10_000 })
    await group(page, 'sample').locator('[data-field="seed"] input').focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
