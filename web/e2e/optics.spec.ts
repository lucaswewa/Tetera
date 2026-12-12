// Covers: src/features/optics/, src/features/jobs/jobs.ts, src/app/ControlTab.vue,
// src/app/strings/, src/ui/NumberField.vue
// The objective and the light panels in Chromium (P4.06c), against a real server's simulated
// instrument: the objective fitted on one page shown on another at once, as its socket tells it;
// while a scan runs, every panel's controls wait, the
// pane naming the scan, Halt doesn't, and the light changed meanwhile is refused by the server,
// naming the scan; all of it back once the scan ends; and the panels passing axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

/** Property `name` of `thing`, as the server has it. */
const read = async (url: string, thing: string, name: string): Promise<unknown> =>
  (await fetch(`${url}/${thing}/${name}`)).json()

/** Panel `name`. */
const panel = (page: Page, name: string) => page.locator(`[data-panel="${name}"]`)

/** The Control tab, its objective and light panels showing what the server has. */
async function control(page: Page) {
  await page.goto('/#/control')
  await expect(panel(page, 'objective').getByRole('combobox')).toBeVisible({ timeout: 20_000 })
  await expect(panel(page, 'light').getByRole('switch')).toBeVisible()
}

/** Chooses the objective labelled `label` on `page`. */
async function fit(page: Page, label: string) {
  await panel(page, 'objective').getByRole('combobox').click()
  await page.getByRole('option', { name: label }).click()
}

test('the objective fitted on one page is shown on another at once', async ({
  page,
  context,
  server,
}) => {
  await control(page)
  const other = await context.newPage()
  await control(other)
  const chosen = panel(other, 'objective').getByRole('combobox')
  await expect(chosen).toContainText('20x')
  await fit(page, '10x: 10×, NA 0.28')
  await expect.poll(() => read(server.url, 'objective', 'fitted')).toBe('10x')
  await expect(chosen).toContainText('10x', { timeout: 2_000 })
  await expect(panel(other, 'objective').locator('[data-about]')).toContainText('33.5 mm')
  await fit(other, 'None fitted')
  await expect.poll(() => read(server.url, 'objective', 'fitted')).toBe(null)
  await expect(panel(page, 'objective').getByRole('combobox')).toContainText('None fitted', {
    timeout: 2_000,
  })
  await other.close()
})

test('while a scan runs, the controls wait, naming it, the server refuses the light, and all come back after', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'optics' })
  await control(page)
  const held = page.locator('[data-held]')
  // Empty, the line takes no room under the title.
  expect((await held.boundingBox())?.height).toBe(0)
  const job = (await act(api, '/scan/scan', {
    project: 'optics',
    name: 'held',
    pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
  })) as { id: string }
  await expect(held).toContainText('scan', { timeout: 10_000 })
  await expect(held).toHaveAttribute('role', 'status')
  const waiting = [
    page.locator('[data-panel="camera"] [data-field="exposure"] input'),
    page.locator('[data-panel="stage"] [data-way="x+"]'),
    panel(page, 'stage').getByRole('button', { name: 'Move', exact: true }),
    panel(page, 'autofocus').getByRole('button', { name: 'Autofocus' }),
    panel(page, 'autofocus').locator('[data-field="range"] input'),
    panel(page, 'objective').getByRole('combobox'),
    panel(page, 'light').getByRole('switch'),
    panel(page, 'light').locator('[data-field="intensity"] input'),
    panel(page, 'light').locator('[data-field="colour_temperature"] input'),
  ]
  for (const control of waiting) await expect(control).toBeDisabled()
  await expect(page.getByRole('button', { name: 'Halt' })).toBeEnabled()
  expect(await axeFaults(page)).toEqual([])
  // The light changed meanwhile, as another program would: refused, naming the scan.
  const before = await read(server.url, 'illumination', 'state')
  const refused = await fetch(`${server.url}/illumination/intensity`, {
    method: 'PUT',
    headers: { 'content-type': 'application/json' },
    body: '0.25',
  })
  const why = await refused.text()
  expect(refused.ok, why).toBe(false)
  expect(why).toContain(job.id)
  expect(why).toContain('scan')
  expect(await read(server.url, 'illumination', 'state')).toEqual(before)
  await act(api, '/jobs/cancel', { id: job.id })
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state, {
      timeout: 40_000,
    })
    .toBe('cancelled')
  await expect(held).toBeEmpty()
  for (const control of waiting) await expect(control).toBeEnabled()
  const intensity = panel(page, 'light').locator('[data-field="intensity"] input')
  await intensity.fill('25')
  await intensity.press('Enter')
  await expect.poll(() => read(server.url, 'illumination', 'intensity')).toBe(0.25)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the objective and light panels pass axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await control(page)
    await panel(page, 'objective').getByRole('combobox').focus()
    expect(await axeFaults(page)).toEqual([])
    await panel(page, 'light').getByRole('switch').focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
