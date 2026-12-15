// Covers: src/features/power/, src/api/power.ts, src/api/connection.ts, src/features/shell/
// The Power tab in Chromium (P4.11d), against a real server: a dry run asked, its commands and
// countdown shown, confirmed, and its outcome; a restart that acts, on a server whose power runs
// stand-ins in its own folder, then the server restarted by the fixture in its folder and on its
// port, the app *Restarting* meanwhile and back by itself; a reboot refused while a scan runs,
// naming it, then forced; and the tab passing axe in both themes, its dialog open.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { ran, removeServer, startServer } from './server.ts'

const action = (page: Page, name: string) => page.locator(`[data-action="${name}"]`)
const dialog = (page: Page) => page.getByRole('alertdialog')
const word = (page: Page) => page.locator('.connection-word')

/** The tab, its actions read and the connection Online. */
async function open(page: Page, url = '') {
  await page.goto(`${url}/#/power`)
  await expect(word(page)).toHaveAttribute('data-state', 'online')
  await expect(action(page, 'shutdown')).toBeVisible()
}

test('a dry run is asked, its commands and countdown shown, confirmed, and its outcome said', async ({
  page,
}) => {
  await open(page)
  await expect(page.getByText('The server makes every action a dry run')).toBeVisible()
  await expect(action(page, 'restart_service').locator('code')).toHaveText(
    'systemctl restart --no-block tetera.service',
  )
  await page.getByRole('button', { name: 'Restart the service…' }).click()
  await expect(dialog(page)).toContainText("Restart Tetera's service?")
  await expect(dialog(page).locator('[data-dry-run]')).toBeVisible()
  await expect(dialog(page).locator('code')).toHaveText(
    'systemctl restart --no-block tetera.service',
  )
  // The countdown, from 30.
  const left = dialog(page).locator('[data-left]')
  await expect(left).toHaveText(/^Confirm within (30|29) seconds\.$/)
  await expect(left).toHaveText(/^Confirm within 2\d seconds\.$/)
  await dialog(page).getByRole('button', { name: 'Restart the service' }).click()
  await expect(dialog(page)).toHaveCount(0)
  await expect(action(page, 'restart_service').getByRole('status')).toHaveText(
    'Done as a dry run: the commands were logged, and none was run.',
  )
  await expect(word(page)).toHaveAttribute('data-state', 'online')
})

test('a restart acts, and the app is Restarting until the server is back by itself', async ({
  page,
}) => {
  const first = await startServer({ acting: true })
  let again: Awaited<ReturnType<typeof startServer>> | undefined
  try {
    await open(page, first.url)
    await expect(page.getByText('The server makes every action a dry run')).toHaveCount(0)
    await page.getByRole('button', { name: 'Restart the service…' }).click()
    await expect(dialog(page).locator('code')).toHaveText(
      'systemctl --user restart --no-block tetera-e2e.service',
    )
    await expect(dialog(page).locator('[data-dry-run]')).toHaveCount(0)
    await dialog(page).getByRole('button', { name: 'Restart the service' }).click()
    const outcome = action(page, 'restart_service').getByRole('status')
    await expect(outcome).toContainText('Confirmed: the server restarts')
    await expect(outcome.locator('pre')).toHaveText('the stand-in for systemctl ran')
    expect(await ran(first)).toEqual(['systemctl --user restart --no-block tetera-e2e.service'])
    // The restart itself, as systemd would: the server stopped, and started again in its
    // folder and on its port.
    expect(await first.stop()).toBe(0)
    await expect(word(page)).toHaveAttribute('data-state', 'restarting')
    await expect(word(page)).toHaveText(/Restarting$/)
    await expect(page.getByRole('heading', { name: 'Tetera is restarting…' })).toBeVisible()
    again = await startServer({ folder: first.folder, port: first.port })
    await expect(word(page)).toHaveAttribute('data-state', 'online', { timeout: 15_000 })
    await expect(page.getByRole('heading', { name: 'Power', level: 1 })).toBeVisible()
    await expect(action(page, 'restart_service').getByRole('status')).toContainText(
      'Confirmed: the server restarts',
    )
    // Lost later, it is Lost: the restart expected came back.
    expect(await again.stop()).toBe(0)
    await expect(word(page)).toHaveAttribute('data-state', 'lost')
  } finally {
    await first.stop()
    await again?.stop()
    await removeServer(first)
  }
})

test('a reboot is refused while a scan runs, naming it, and forced', async ({ page, server }) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'power' })
  const scan = (await act(api, '/scan/scan', {
    project: 'power',
    name: 'held',
    pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
  })) as { id: string }
  try {
    await open(page)
    await page.getByRole('button', { name: 'Reboot the PC…' }).click()
    const refused = action(page, 'reboot').getByRole('alert')
    await expect(refused).toContainText(
      'reboot is refused while a hardware job is queued or running: scan (',
    )
    await expect(refused).toContainText(`job ${scan.id})`)
    await expect(dialog(page)).toHaveCount(0)
    await refused.getByRole('button', { name: 'Force it' }).click()
    await expect(dialog(page).locator('[data-forced]')).toBeVisible()
    await dialog(page).getByRole('button', { name: 'Reboot' }).click()
    await expect(action(page, 'reboot').getByRole('status')).toHaveText(
      'Done as a dry run: the commands were logged, and none was run.',
    )
    await expect(action(page, 'reboot').getByRole('alert')).toHaveCount(0)
  } finally {
    await act(api, '/jobs/cancel', { id: scan.id }).catch(() => undefined)
    await expect
      .poll(
        async () => ((await act(api, '/jobs/get', { id: scan.id })) as { state: string }).state,
        {
          timeout: 40_000,
        },
      )
      .toMatch(/^(cancelled|succeeded|failed)$/)
  }
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Power tab passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await open(page)
    await page.getByRole('button', { name: 'Reboot the PC…' }).click()
    await expect(dialog(page).locator('[data-left]')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
    await dialog(page).getByRole('button', { name: 'Reboot' }).click()
    await expect(action(page, 'reboot').getByRole('status')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
  })
}
