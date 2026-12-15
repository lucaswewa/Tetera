// Covers: src/features/about/, src/api/about.ts
// The About tab in Chromium (P4.11c′), against a real server: the version and the commit it is
// built from as the `system` Thing says them, the commit and the user's guide linked in the
// repository the build names, and its uptime counting; what it runs on; the licences of the
// server's crates, as its build recorded them, and of the app's packages, as the app's own build
// recorded them, counted and listed, with the notices; and the tab passes axe in both themes.

import { readFile } from 'node:fs/promises'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { dist } from './server.ts'

const fact = (page: Page, name: string) => page.locator(`[data-fact="${name}"] dd`)
const list = (page: Page, name: 'crates' | 'packages') => page.locator(`[data-list="${name}"]`)

/** The packages the app's build recorded. */
async function bundled(): Promise<{ name: string; version: string; licence: string | null }[]> {
  return JSON.parse(await readFile(join(dist, '.packages.json'), 'utf8')) as never
}

/** The counts by licence a list shows, added up. */
async function counted(page: Page, name: 'crates' | 'packages'): Promise<number> {
  const counts = await list(page, name).locator('.counts .count').allTextContents()
  return counts.reduce((sum, one) => sum + Number(one), 0)
}

test('says what it is, as the server says, its commit and guide linked, and its uptime counting', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  const [version, build] = await Promise.all([
    api.read('/system/version'),
    api.read('/system/build'),
  ])
  await page.goto('/#/about')
  await expect(fact(page, 'version')).toHaveText(version)
  const guide = page.locator('[data-guide]')
  if (build.commit) {
    const commit = fact(page, 'commit').getByRole('link')
    await expect(commit).toHaveText(build.commit.slice(0, 7))
    await expect(commit).toHaveAttribute('href', `${build.repository}/commit/${build.commit}`)
    await expect(guide).toHaveAttribute(
      'href',
      `${build.repository}/tree/${build.commit}/docs/user-guide`,
    )
  } else {
    await expect(fact(page, 'commit')).toHaveText(
      'A build without its history: the commit is unknown.',
    )
  }
  await expect(guide).toHaveText("The user's guide")
  // The uptime counts on.
  const uptime = fact(page, 'uptime')
  await expect(uptime).toHaveText(/^\d+ s$/)
  const first = await uptime.textContent()
  await expect(uptime).not.toHaveText(first ?? '')
  // What it runs on.
  await expect(fact(page, 'distribution')).not.toHaveText('—')
  await expect(fact(page, 'sensor')).toHaveText(/^\d+ × \d+ pixels$/)
  await expect(fact(page, 'memory')).toHaveText(/ available of /)
  await expect(page.locator('[data-disk="data"] dd')).toContainText(' free of ')
  await expect(page.locator('[data-disk="scratch"] dt')).toHaveText('The scratch root')
})

test("lists the licences of the server's crates and the app's packages, and the notices", async ({
  page,
}) => {
  await page.goto('/#/about')
  // The crates, as the server's build recorded them; none without a licence.
  const crates = list(page, 'crates')
  await expect(crates.getByRole('heading')).toHaveText(/^The server's crates, \d{3,}$/)
  const many = Number(/\d+$/.exec((await crates.getByRole('heading').textContent()) ?? '')?.[0])
  expect(await counted(page, 'crates')).toBe(many)
  await expect(crates.locator('.counts')).not.toContainText('None given')
  await crates.getByText(`Each of the ${String(many)}`).click()
  await expect(crates.locator('tbody tr')).toHaveCount(many)
  await expect(crates.locator('[data-package="teta-wot"] td').nth(2)).toHaveText('MIT')
  await expect(crates.locator('[data-package="tetera-api"]')).toHaveCount(0)
  // The packages, as the app's build recorded them.
  const recorded = await bundled()
  const packages = list(page, 'packages')
  await expect(packages.getByRole('heading')).toHaveText(
    `The app's packages, ${String(recorded.length)}`,
  )
  expect(await counted(page, 'packages')).toBe(recorded.length)
  await packages.getByText(`Each of the ${String(recorded.length)}`).click()
  const vue = recorded.find((one) => one.name === 'vue')!
  await expect(packages.locator('[data-package="vue"] td')).toHaveText(['vue', vue.version, 'MIT'])
  // The notices, as the repository keeps them.
  await page.locator('[data-notices] summary').click()
  await expect(page.locator('[data-notices] pre')).toContainText('## libjpeg-turbo')
  await expect(page.getByRole('alert')).toHaveCount(0)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the About tab passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/#/about')
    await list(page, 'packages').locator('summary').click()
    await page.locator('[data-notices] summary').click()
    await expect(page.locator('[data-notices] pre')).toBeVisible()
    await expect(fact(page, 'uptime')).toHaveText(/\d/)
    expect(await axeFaults(page)).toEqual([])
  })
}
