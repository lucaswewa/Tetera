// Covers: src/features/camera/, src/features/simulator/, e2e/server.ts
// The app on the MIChrome 20 (P5.03c″), against a real server serving the camera's session
// played back in its place: the camera panel from the capabilities its driver read, 8 or 16 bits
// and its ranges to four figures, with no binning of the HAL's and free-running alone; the
// Simulator section offering the virtual stage's faults alone; and the status's camera line.
// Nothing streams: the session holds the camera's open and its close, and no frame.

import { expect, test, type Page } from '@playwright/test'
import { resolve } from 'node:path'
import { removeServer, startServer, type Server } from './server.ts'

test.describe.configure({ mode: 'serial' })

/** The session of the camera opened, as the driver's tests replay it. */
const SESSION = resolve(
  import.meta.dirname,
  '../../crates/tetera-tucsen/tests/sessions/opened.jsonl',
)

let server: Server | undefined

test.beforeAll(async () => {
  server = await startServer({
    camera: ['driver = "tucsen"', `session = ${JSON.stringify(SESSION)}`],
  })
})

test.afterAll(async () => {
  if (server === undefined) return
  expect(await server.stop(), 'the server stops when asked').toBe(0)
  await removeServer(server)
})

/** The camera panel's field `name`. */
const field = (page: Page, name: string) => page.locator(`[data-field="${name}"]`)

test('the camera panel shows the MIChrome 20 as its driver read it', async ({ page }) => {
  await page.goto(`${server!.url}/#/control`)
  await expect(field(page, 'exposure').locator('input')).toBeVisible({ timeout: 20_000 })
  await expect(field(page, 'mode')).toContainText('full, 5472 × 3648')
  await expect(field(page, 'bit_depth')).toContainText('16 bits')
  // The SDK's float limits, shown to four figures: 0.03688888929900713 to 4135.98671722412.
  await expect(field(page, 'exposure')).toContainText('0.03689 to 4136')
  await expect(field(page, 'gain')).toContainText('0 to 240')
  await expect(field(page, 'binning')).toHaveCount(0)
  // Its modes as the session's rates give them, at 16 bits.
  await field(page, 'mode').getByRole('combobox').click()
  await expect(page.getByRole('option')).toHaveText([
    'full, 5472 × 3648, 7 fps',
    'binned 2 × 2, 2736 × 1824, 27 fps',
    'binned 3 × 3, 1824 × 1216, 34 fps',
  ])
  await page.keyboard.press('Escape')
  // A camera that isn't the simulator's starts balanced at 1, 1, 1.
  for (const channel of ['red', 'green', 'blue'])
    await expect(field(page, `white_balance.${channel}`).locator('input')).toHaveValue('1')
})

test('the Simulator section offers the virtual stage’s faults alone', async ({ page }) => {
  await page.goto(`${server!.url}/#/settings/simulator`)
  await expect(page.locator('[data-real-camera]')).toContainText('The camera is tucsen')
  await expect(page.locator('[data-group="sample"]')).toHaveCount(0)
  await expect(page.locator('[data-group="target"]')).toHaveCount(0)
  await expect(page.locator('[data-fault]')).toHaveCount(3)
  await expect(page.locator('[data-said]').first()).toBeVisible()
})

test('the status says the camera is there, not streaming', async () => {
  const status = (await (await fetch(`${server!.url}/status/status`)).json()) as {
    subsystems: { name: string; level: string; reasons: string[] }[]
  }
  const camera = status.subsystems.find((one) => one.name === 'camera')
  expect(camera).toMatchObject({ level: 'ok', reasons: ['not streaming'] })
  expect(await (await fetch(`${server!.url}/camera/disconnected`)).json()).toBeNull()
})
