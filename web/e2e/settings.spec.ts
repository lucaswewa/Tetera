// Covers: src/features/settings/, src/api/power.ts, src/app/router.ts
// The Settings tab in Chromium (P4.11a), against a real server: the log filter set, in force at
// once, and reset to the configuration's; a scratch folder kept for the next start, the restart
// it needs said with its reason and confirmed, a dry run, through Power's two steps, the server
// still up; the folder reset, and nothing waits. And the tab passing axe in both themes, the
// restart's dialog open.

import type { Page } from '@playwright/test'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

const button = (page: Page, name: string, within = 'main') =>
  page.locator(within).getByRole('button', { name, exact: true })

/** The System section's form for `field`: the field and its buttons. */
const setting = (page: Page, field: 'data' | 'scratch' | 'filter') =>
  page.locator(`[data-field="${field}"]`)

test("the log filter is in force at once, and goes back to the configuration's", async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await page.goto('/#/settings')
  const sections = page.getByRole('navigation', { name: 'Sections' })
  await expect(sections.locator('a[aria-current="page"]')).toHaveText('System')
  const filter = setting(page, 'filter')
  await expect(filter.locator('.hint')).toContainText(
    "In force now: info. The configuration's: info.",
  )
  await filter.getByRole('textbox', { name: 'Log filter' }).fill('info,tetera_api=debug')
  await filter.getByRole('textbox').press('Enter')
  await expect(filter.locator('.hint')).toContainText('In force now: info,tetera_api=debug.')
  expect(await api.read('/logs/filter')).toBe('info,tetera_api=debug')
  // A filter that isn't one: refused at the field, in the server's words, nothing changed.
  await filter.getByRole('textbox').fill('tetera=loud')
  await button(page, 'Apply', '[data-field="filter"]').click()
  await expect(filter.locator('.error')).toContainText("isn't a log filter")
  expect(await api.read('/logs/filter')).toBe('info,tetera_api=debug')
  // Reset: the configuration's again, and the field empty.
  await button(page, 'Reset', '[data-field="filter"]').click()
  await expect(filter.locator('.hint')).toContainText('In force now: info.')
  await expect(filter.getByRole('textbox')).toHaveValue('')
  await expect(filter.locator('.error')).toHaveCount(0)
  expect(await api.read('/logs/filter')).toBe('info')
  expect(await api.read('/settings/settings')).toMatchObject({
    settings: { log: { filter: null } },
  })
})

test('a folder kept for the next start asks for a restart, which is confirmed as a dry run', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await page.goto('/#/settings/system')
  await expect(page.locator('[data-section="system"]')).toBeVisible()
  await expect(page.locator('[data-panel="restart"]')).toHaveCount(0)
  const { data_root: data } = (await api.read('/settings/settings')) as { data_root: string }
  const scratch = setting(page, 'scratch')
  await scratch.getByRole('textbox', { name: 'Scratch folder' }).fill('/tmp/tetera-elsewhere')
  await button(page, 'Apply', '[data-field="scratch"]').click()
  const banner = page.locator('[data-panel="restart"]')
  await expect(banner.getByRole('heading')).toHaveText('A restart is needed')
  await expect(banner.locator('li')).toHaveText([
    /^The scratch root moves to \/tmp\/tetera-elsewhere at the next start: it is .+ now\.$/,
  ])
  await expect(scratch.locator('.hint')).toContainText('The change is taken at the next start.')
  // The data root left as it was.
  await expect(setting(page, 'data').getByRole('textbox')).toHaveValue('')
  expect(await api.read('/settings/settings')).toMatchObject({
    settings: { data: { root: null, scratch: '/tmp/tetera-elsewhere' } },
    data_root: data,
  })
  // Asked of Power: the dialog says what would run, and that it is a dry run.
  await button(page, 'Restart Tetera…', '[data-panel="restart"]').click()
  const dialog = page.getByRole('alertdialog')
  await expect(dialog.getByRole('heading')).toHaveText('Restart Tetera?')
  await expect(dialog).toContainText('A dry run: the server only logs what it would run.')
  await expect(dialog.locator('code')).toContainText(['tetera.service'])
  await dialog.getByRole('button', { name: 'Restart', exact: true }).click()
  await expect(dialog).toBeHidden()
  await expect(page.locator('.notice')).toContainText(
    'A dry run: nothing restarted. The server logged what it would run.',
  )
  // The server still up, and the change still waiting; reset, nothing waits.
  expect(await api.read('/settings/settings')).toMatchObject({
    restart_needed: [{ what: 'scratch_root' }],
  })
  await button(page, 'Reset', '[data-field="scratch"]').click()
  await expect(banner).toHaveCount(0)
  await expect(scratch.getByRole('textbox')).toHaveValue('')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Settings tab passes axe in ${scheme}, the restart's dialog open`, async ({
    page,
    server,
  }) => {
    await page.emulateMedia({ colorScheme: scheme })
    const api = new Api(server.url)
    await page.goto('/#/settings')
    await expect(page.locator('[data-section="system"]')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
    await setting(page, 'data').getByRole('textbox').fill('/tmp/tetera-moved')
    await button(page, 'Apply', '[data-field="data"]').click()
    await expect(page.locator('[data-panel="restart"]')).toBeVisible()
    // The change followed to its end: the fields wait until it is.
    await expect(button(page, 'Reset', '[data-field="data"]')).toBeEnabled()
    await setting(page, 'filter').getByRole('textbox').fill('tetera=loud')
    await setting(page, 'filter').getByRole('textbox').press('Enter')
    await expect(setting(page, 'filter').locator('.error')).toBeVisible()
    expect(await axeFaults(page)).toEqual([])
    await button(page, 'Restart Tetera…', '[data-panel="restart"]').click()
    await expect(page.getByRole('alertdialog').locator('code')).not.toHaveCount(0)
    expect(await axeFaults(page, '[role="alertdialog"]')).toEqual([])
    await page.keyboard.press('Escape')
    expect(await api.read('/settings/settings')).toMatchObject({
      restart_needed: [{ what: 'data_root' }],
    })
  })
}
