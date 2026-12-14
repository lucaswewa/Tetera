// Covers: src/features/extensions/, src/api/uploads.ts, src/features/settings/SettingsTab.vue, src/app/SettingsRoute.vue
// The Extensions section in Chromium (P4.11b″), against a real server: the fixture's package
// chosen and sent through the section to the extensions' route, listed as waiting for a restart,
// which the restart above it says; the same package again changing nothing; the server started
// again, the fixture loaded, then disabled and enabled again, removed and kept, each waiting
// until the next start; a package the server refuses; and the section passes axe in both
// themes.

import type { Page } from '@playwright/test'
import { axeFaults } from './axe.ts'
import { fixturePackage, installFixture, zip } from './extension.ts'
import { expect, test } from './fixtures.ts'
import { removeServer, startServer } from './server.ts'

const ID = 'org.example.artifacts'
const section = (page: Page) => page.locator('[data-extensions]')
const row = (page: Page) => section(page).locator(`[data-extension="${ID}"]`)
/** What the row says a start does: this one's, or the next's. */
const start = (page: Page, when: 'now' | 'next') => row(page).locator(`[data-start="${when}"] dd`)
const waits = (page: Page) => row(page).locator('.waits')
const restart = (page: Page) => page.locator('[data-panel="restart"]')
const done = (page: Page) => section(page).locator('[data-group="install"] [role="status"]')

/** `bytes` chosen as a package with the section's chooser. */
async function choose(page: Page, bytes: Uint8Array, name = 'artifacts-0.1.0.tetx') {
  await section(page)
    .locator('input[data-choose]')
    .setInputFiles({ name, mimeType: 'application/octet-stream', buffer: Buffer.from(bytes) })
}

test('a package uploaded waits for a restart, is loaded after it, and is changed', async ({
  page,
}) => {
  // A server of the test's own, as it is stopped and started again on its port.
  let server = await startServer()
  try {
    await page.goto(`${server.url}/#/settings/extensions`)
    await expect(section(page).getByText('No extension is installed.')).toBeVisible()
    const posted: string[] = []
    page.on('request', (request) => {
      const { pathname } = new URL(request.url())
      // The shell's own calls, such as the jobs' list, aren't the section's.
      if (request.method() === 'POST' && pathname.startsWith('/extensions/')) posted.push(pathname)
    })
    await choose(page, await fixturePackage())
    await expect(done(page)).toHaveText('Artifacts 0.1.0 is installed, for the next start.')
    expect(posted).toEqual(['/extensions/packages'])
    await expect(row(page).locator('h3')).toHaveText('Artifacts')
    await expect(row(page).locator('.by')).toHaveText('Example · MIT · Rust')
    await expect(row(page).locator('[data-adds="workflows"] dd')).toHaveText('fixture.keeps')
    await expect(waits(page)).toHaveText('Waits for a restart')
    await expect(start(page, 'now')).toHaveText('Installed since this start')
    await expect(start(page, 'next')).toHaveText('Loads it')
    // The restart above the section says so, in the server's words, read again at once.
    await expect(restart(page)).toContainText(
      `${ID} 0.1.0 is installed: it loads at the next start.`,
    )
    // The same package again changes nothing.
    await choose(page, await fixturePackage())
    await expect(done(page)).toHaveText('Artifacts 0.1.0 is installed already: nothing changed.')

    // Started again: loaded, and nothing waits.
    expect(await server.stop()).toBe(0)
    server = await startServer({ folder: server.folder, port: server.port })
    await expect(start(page, 'now')).toHaveText('Loaded', { timeout: 20_000 })
    await expect(waits(page)).toHaveCount(0)
    await expect(start(page, 'next')).toHaveCount(0)
    await expect(restart(page)).toHaveCount(0)

    // Disabled, it waits; enabled again, nothing does.
    await section(page).getByRole('button', { name: 'Disable Artifacts' }).click()
    await expect(start(page, 'next')).toHaveText('Disabled')
    await expect(waits(page)).toBeVisible()
    await expect(restart(page)).toContainText(`${ID} is disabled at the next start.`)
    await section(page).getByRole('button', { name: 'Enable Artifacts' }).click()
    await expect(waits(page)).toHaveCount(0)
    await expect(restart(page)).toHaveCount(0)
    // Removed, it keeps its name; kept, nothing waits.
    await section(page).getByRole('button', { name: 'Remove Artifacts' }).click()
    await expect(start(page, 'next')).toHaveText('Removes it')
    await expect(row(page).locator('h3')).toHaveText('Artifacts')
    await expect(restart(page)).toContainText(`${ID} is removed at the next start.`)
    await section(page).getByRole('button', { name: 'Keep Artifacts' }).click()
    await expect(waits(page)).toHaveCount(0)
    await expect(section(page).getByRole('button', { name: 'Disable Artifacts' })).toBeEnabled()
    expect(posted).toEqual([
      '/extensions/packages',
      '/extensions/packages',
      '/extensions/disable',
      '/extensions/enable',
      '/extensions/remove',
      '/extensions/enable',
    ])
  } finally {
    await server.stop()
    await removeServer(server)
  }
})

test('a package the server refuses is said in its words, and nothing is listed', async ({
  page,
}) => {
  await page.goto('/#/settings/extensions')
  await expect(section(page).getByText('No extension is installed.')).toBeVisible()
  await choose(page, zip({ 'readme.txt': new TextEncoder().encode('not a package') }), 'odd.tetx')
  await expect(section(page).locator('[data-group="install"] [role="alert"]')).toContainText(
    /^Not installed: .*manifest/,
  )
  await expect(done(page)).toHaveCount(0)
  await expect(section(page).getByText('No extension is installed.')).toBeVisible()
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Extensions section passes axe in ${scheme}`, async ({ page, server }) => {
    await installFixture(server.url)
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/#/settings/extensions')
    await expect(waits(page)).toBeVisible()
    await section(page).getByRole('button', { name: 'Remove Artifacts' }).click()
    await expect(start(page, 'next')).toHaveText('Removes it')
    await section(page).getByRole('button', { name: 'Keep Artifacts' }).focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
