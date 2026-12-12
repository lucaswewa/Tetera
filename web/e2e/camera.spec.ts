// Covers: src/features/camera/, src/app/ControlTab.vue, src/app/strings/
// The camera panel in Chromium (P4.06a), against a real server's simulated camera: the exposure
// typed while the camera streams, taken without stopping it, its frames at the new exposure, and
// shown on a second page as the camera's socket tells it; the fields held back while a scan
// runs, the pane naming it, and a write taken once the scan has gone (P4.06c); and the pane
// passing axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

// In order, in one worker: a streaming debug server renders its frames on every core (P4.05b).
test.describe.configure({ mode: 'default' })

/** Property `name` of the camera, as the server has it. */
const camera = async (url: string, name: string): Promise<unknown> =>
  (await fetch(`${url}/camera/${name}`)).json()

/** The camera panel's field `name`. */
const field = (page: Page, name: string) => page.locator(`[data-field="${name}"]`)

/** The Control tab, its camera panel showing the camera's settings. */
async function control(page: Page) {
  await page.goto('/#/control')
  await expect(field(page, 'exposure').locator('input')).toBeVisible({ timeout: 20_000 })
}

/** Types `text` into the exposure, and commits it. */
async function exposure(page: Page, text: string) {
  const input = field(page, 'exposure').locator('input')
  await input.fill(text)
  await input.press('Enter')
}

test('the exposure typed while the camera streams reaches it, and a second page', async ({
  page,
  context,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/camera/start_streaming', null)
  await control(page)
  const other = await context.newPage()
  await control(other)
  await expect(field(other, 'exposure').locator('input')).toHaveValue('10')
  await exposure(page, '5')
  await expect.poll(() => camera(server.url, 'exposure')).toBe(5)
  expect(await camera(server.url, 'streaming'), 'still streaming').toBe(true)
  // Frames come at the new exposure: the camera was started again, not left stopped.
  await expect
    .poll(
      async () => ((await camera(server.url, 'last_frame')) as { exposure?: number })?.exposure,
      {
        timeout: 30_000,
      },
    )
    .toBe(5)
  await expect(field(other, 'exposure').locator('input')).toHaveValue('5')
  await expect(field(page, 'exposure')).not.toContainText('busy')
})

test('the fields wait while a scan runs, the pane naming it, and a write is taken after', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'camera' })
  await control(page)
  const job = (await act(api, '/scan/scan', {
    project: 'camera',
    name: 'held',
    pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
  })) as { id: string }
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state)
    .toBe('running')
  await expect(page.locator('[data-held]')).toContainText('scan', { timeout: 10_000 })
  await expect(field(page, 'exposure').locator('input')).toBeDisabled()
  await expect(field(page, 'mode').getByRole('combobox')).toBeDisabled()
  await act(api, '/jobs/cancel', { id: job.id })
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state, {
      timeout: 40_000,
    })
    .toBe('cancelled')
  // The scan gone, the next write is taken.
  await expect(field(page, 'exposure').locator('input')).toBeEnabled()
  await exposure(page, '6')
  await expect.poll(() => camera(server.url, 'exposure')).toBe(6)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the camera panel passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await control(page)
    await field(page, 'mode').getByRole('combobox').focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
