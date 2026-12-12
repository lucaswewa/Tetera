// Covers: src/features/workflows/, src/ui/schema/, src/app/ScanTab.vue, src/features/scan/ScanTab.vue, test/workflows.ts, e2e/extension.ts
// The extensions' workflows in the Scan tab in Chromium (P4.07c′), against a real server with the
// fixture extension `ext-fixture-workflow` installed, whose parameters are a `oneOf`: one run from
// its form, where it says, and its dataset opened in the Gallery; one that goes on until it is
// cancelled, followed through the page loaded again; a panel's, refused by the server at its field,
// then run; and the tab passing axe in both themes as a workflow lacks something, failed and done.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { installFixture, VIEW, workflowPackage } from './extension.ts'
import { expect, test as base } from './fixtures.ts'
import { field, planned, scanTab } from './scan.ts'
import { removeServer, startServer, type Server } from './server.ts'

/** Each test's server has the extension, loaded at its second start, and what its tour needs: a
 * project, and a recipe. */
const test = base.extend<{ server: Server }>({
  // eslint-disable-next-line no-empty-pattern
  server: async ({}, use, testInfo) => {
    const first = await startServer()
    await installFixture(first.url, await workflowPackage())
    expect(await first.stop(), 'the server stops when asked').toBe(0)
    const server = await startServer({ folder: first.folder })
    try {
      const api = new Api(server.url)
      await act(api, '/datasets/create_project', { name: 'p' })
      await act(api, '/pipeline/save_recipe', { recipe: VIEW } as never)
      await use(server)
    } finally {
      const how = await server.stop()
      if (testInfo.status !== testInfo.expectedStatus) {
        await testInfo.attach('server.log', { path: server.log, contentType: 'text/plain' })
      }
      await removeServer(server)
      expect(how, 'the server stops when asked').toBe(0)
    }
  },
})

const pick = async (page: Page, name: string, option: string) => {
  await field(page, name).first().getByRole('combobox').click()
  await page.getByRole('option', { name: option, exact: true }).click()
}
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
const run = (page: Page) => page.locator('[data-run]')
const stands = (page: Page, how: string) =>
  expect(run(page)).toHaveAttribute('data-run', how, { timeout: 100_000 })
const x = (page: Page) => field(page, 'x').locator('input')

/** The Scan tab, with `name` chosen of what is offered. */
async function offered(page: Page, name: string) {
  await scanTab(page)
  await pick(page, 'runs', name)
  await expect(page.locator('[data-offer] h2')).toHaveText(name)
  await expect(field(page, 'runs').getByRole('combobox')).toBeFocused()
}

test('a workflow is run from its form, and its dataset opened in the Gallery', async ({
  page,
  server,
}) => {
  // The tour autofocuses, which takes a debug server some 20 s, and more when it is busy.
  test.setTimeout(150_000)
  const api = new Api(server.url)
  await offered(page, 'fixture.does')
  // Its first variant, the tour, lacks where to.
  await button(page, 'Run').click()
  await expect(x(page)).toBeFocused()
  await expect(field(page, 'x')).toContainText('Needed')
  // Another, and back: its field is its own again.
  await pick(page, '', 'Nothing')
  await expect(x(page)).toHaveCount(0)
  await pick(page, '', 'Tour')
  await x(page).fill('2345')
  await button(page, 'Run').click()
  await stands(page, 'succeeded')
  await expect(run(page).getByRole('status')).toHaveText(/^Done in \d+ s\.$/)
  expect(await api.read('/stage/position'), 'where the form said').toMatchObject({ x: 2345 })

  const [made, ...others] = (await act(api, '/datasets/list', { project: 'p' })) as { id: string }[]
  expect(others).toEqual([])
  await page.getByText('What it gave').click()
  await expect(run(page).locator('pre')).toContainText('"refused"')
  await run(page).getByRole('link', { name: 'Open “d”, in p, in the Gallery' }).click()
  await expect(page).toHaveURL(new RegExp(`#/gallery/${made!.id}$`))
  // Come back to, it is chosen still, its form as it was, and its run said.
  await page.getByRole('link', { name: 'Scan' }).click()
  await stands(page, 'succeeded')
  await expect(x(page)).toHaveValue('2345')
  await pick(page, 'runs', 'A scan')
  await planned(page)
})

test('one that goes on is followed through the page loaded again, and cancelled', async ({
  page,
}) => {
  await offered(page, 'fixture.does')
  await pick(page, '', 'Moves')
  await button(page, 'Run').press('Enter')
  await stands(page, 'running')
  await expect(button(page, 'Run')).toBeDisabled()
  await page.reload()
  await planned(page)
  await pick(page, 'runs', 'fixture.does')
  await stands(page, 'running')
  await button(page, 'Cancel').press('Enter')
  await stands(page, 'cancelled')
  await expect(run(page).getByRole('status')).toHaveText('Cancelled.')
  await expect(button(page, 'Run')).toBeEnabled()
})

test('a panel of an extension’s is refused at its field, then run', async ({ page }) => {
  await offered(page, 'A tour')
  await button(page, 'Do it').click()
  await expect(x(page)).toBeFocused()
  await expect(field(page, 'x').locator('.error')).toContainText('missing field `x`')
  // The other thing it does takes no place.
  await pick(page, 'does', 'Nothing')
  await expect(field(page, 'x').locator('.error')).toHaveCount(0)
  await button(page, 'Do it').click()
  await stands(page, 'succeeded')
  await page.getByText('What it gave').click()
  await expect(run(page).locator('pre')).toContainText('"did": "nothing"')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the workflows pass axe in ${scheme}: lacking, failed and done`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await offered(page, 'fixture.does')
    await button(page, 'Run').click()
    await expect(field(page, 'x')).toContainText('Needed')
    expect(await axeFaults(page), 'lacking').toEqual([])
    await pick(page, '', 'Fails')
    await button(page, 'Run').click()
    await stands(page, 'failed')
    await expect(run(page).getByRole('status')).toContainText('it is meant to fail')
    expect(await axeFaults(page), 'failed').toEqual([])
    await pick(page, '', 'Nothing')
    await button(page, 'Run').click()
    await stands(page, 'succeeded')
    await page.getByText('What it gave').click()
    expect(await axeFaults(page), 'done').toEqual([])
  })
}
