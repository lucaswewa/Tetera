// The baselines (P4.12b, Q49): each tab, in each theme, as a picture kept beside this file,
// sixteen, in Chromium on Linux. Each from a server of its own with fixed data, a project
// *Kidney* holding a capture *cortex*, and the simulator's fixed seed; what changes between runs
// masked: the live frame and its rates, a card's picture and its date, the folders, the log's
// records, About's build, machine and licences, and the status beside the tabs, which WSL's clock
// can make Degraded (R11); the notices it raises are hidden. A token's colour changed breaks the
// baselines that use it.

import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { act } from '../../src/api/actions.ts'
import { Api } from '../../src/api/client.ts'
import { expect, test } from '../fixtures.ts'
import { captured } from '../gallery.ts'

/** A tab: its name, and what shows once it is ready; and what in it changes between runs. */
interface Tab {
  name: string
  ready: (page: Page) => Promise<void>
  masked: (page: Page) => Locator[]
}

const online = (page: Page) =>
  expect(page.locator('.connection-word')).toHaveAttribute('data-state', 'online')
const settled = (page: Page) => expect(page.locator('[aria-busy="true"]')).toHaveCount(0)

const TABS: Tab[] = [
  {
    name: 'control',
    ready: async (page) => {
      await expect(page.locator('[data-panel="camera"]')).toBeVisible()
    },
    masked: (page) => [page.locator('.live .frame'), page.locator('.live .numbers')],
  },
  { name: 'scan', ready: async () => undefined, masked: () => [] },
  {
    name: 'gallery',
    ready: async (page) => {
      await page
        .locator('.projects')
        .getByRole('button', { name: /^Kidney / })
        .click()
      await expect(page.locator('a[data-dataset] img')).toHaveCount(1)
    },
    masked: (page) => [page.locator('a[data-dataset] img'), page.locator('a[data-dataset] time')],
  },
  {
    name: 'workspace',
    ready: (page) => expect(page.locator('a[data-recipe]')).not.toHaveCount(0),
    masked: () => [],
  },
  {
    name: 'settings',
    ready: (page) => expect(page.locator('main h2').first()).toBeVisible(),
    // The folders in use, each test's own.
    masked: (page) => [page.locator('[data-field="data"] .hint, [data-field="scratch"] .hint')],
  },
  {
    name: 'logging',
    ready: (page) => expect(page.locator('[data-seq]')).not.toHaveCount(0),
    // The records, each with its time, and their counts by level.
    masked: (page) => [page.locator('main .counts'), page.locator('main .list')],
  },
  {
    name: 'about',
    ready: (page) => expect(page.locator('[data-list="crates"] .counts')).toBeVisible(),
    // The commit and its date, the time running, the machine; and the licences, which change
    // with every dependency.
    masked: (page) => [
      page.locator('[data-fact="commit"], [data-fact="uptime"]'),
      page.locator('[data-part="platform"] dl, [data-part="compute"] dl, [data-part="memory"] dl'),
      page.locator('[data-part="licences"] .list, [data-part="licences"] .notices'),
    ],
  },
  { name: 'power', ready: async () => undefined, masked: () => [] },
]

/** What is hidden in every picture: the notices, which come and go with the server's status. */
const HIDDEN = join(import.meta.dirname, 'hidden.css')

for (const scheme of ['light', 'dark'] as const) {
  for (const tab of TABS) {
    test(`${tab.name} in ${scheme}`, async ({ page, server }) => {
      const api = new Api(server.url)
      await act(api, '/datasets/create_project', { name: 'Kidney' })
      await captured(api, 'Kidney', 'cortex')
      await page.emulateMedia({ colorScheme: scheme })
      await page.goto(`/#/${tab.name}`)
      await online(page)
      await tab.ready(page)
      await settled(page)
      // The window's own size, 1440 by 900, which each tab fits.
      await expect(page).toHaveScreenshot(`${tab.name}-${scheme}.png`, {
        mask: [page.locator('.status-indicator'), ...tab.masked(page)],
        stylePath: HIDDEN,
      })
    })
  }
}
