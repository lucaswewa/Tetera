// Covers: src/features/theme/, src/features/settings/SettingsTab.vue, src/features/dev/, src/host/, src/ui/theme.ts, src/ui/icons.ts, src/ui/Icon.vue, src/app/, index.html
// The look in Chromium (ADR-0037): the theme and the accent chosen in the Settings tab's Display
// section (P4.11a′), applied and kept over a reload, the gallery drawn in it, and reset to the
// app's own, kept too; System following the computer while the page is open; the first frame in
// the kept theme with the app's script held back; and nothing fetched but the app's files.

import { readFileSync } from 'node:fs'
import type { Page, Route } from '@playwright/test'
import { readRules, resolveColour, rootTokens } from '../src/ui/css.ts'
import type { Accent, Scheme } from '../src/ui/theme.ts'
import { computed, near, show } from './colours.ts'
import { expect, test } from './fixtures.ts'

const rules = readRules(readFileSync(new URL('../src/ui/tokens.css', import.meta.url), 'utf8'))

/** The page's background and the accent's fill as drawn, against what the reader works out. */
async function drawn(page: Page, scheme: Scheme, accent: Accent): Promise<string[]> {
  const tokens = rootTokens(rules, { 'data-accent': accent })
  const seen = await page.evaluate(() => {
    const probe = document.createElement('div')
    probe.style.backgroundColor = 'var(--accent-fill)'
    document.body.append(probe)
    const fill = getComputedStyle(probe).backgroundColor
    probe.remove()
    return { page: getComputedStyle(document.body).backgroundColor, fill }
  })
  const wrong: string[] = []
  for (const [name, got] of [
    ['--surface-page', seen.page],
    ['--accent-fill', seen.fill],
  ] as const) {
    const want = resolveColour(`var(${name})`, tokens, scheme)
    if (!near(computed(got), want)) {
      wrong.push(`${name}: drawn ${show(computed(got))}, ${scheme} ${accent} ${show(want)}`)
    }
  }
  return wrong
}

const root = (page: Page) => page.evaluate(() => ({ ...document.documentElement.dataset }))

test('the theme and the accent chosen in Settings are drawn, kept over a reload, and reset', async ({
  page,
  server,
}) => {
  const fetched: string[] = []
  page.on('request', (request) => fetched.push(request.url()))
  await page.emulateMedia({ colorScheme: 'light' })
  await page.goto('/#/settings/display')
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  await expect(page.getByRole('heading', { level: 2, name: 'Display' })).toBeVisible()
  const reset = page.locator('[data-section="display"]').getByRole('button', { name: 'Reset' })
  await expect(reset).toBeDisabled()
  expect(await root(page)).toEqual({ accent: 'magenta' })
  expect(await drawn(page, 'light', 'magenta')).toEqual([])

  await page.getByLabel('Theme').selectOption('dark')
  await page.getByLabel('Accent').selectOption('fern')
  expect(await root(page)).toEqual({ theme: 'dark', accent: 'fern' })
  expect(await drawn(page, 'dark', 'fern')).toEqual([])

  await page.reload()
  await expect(page.getByLabel('Theme')).toHaveValue('dark')
  await expect(page.getByLabel('Accent')).toHaveValue('fern')
  expect(await root(page)).toEqual({ theme: 'dark', accent: 'fern' })
  expect(await drawn(page, 'dark', 'fern')).toEqual([])

  // The gallery, drawn in the look chosen, with no chooser of its own now.
  await page.goto('/#/dev/gallery')
  await expect(page.getByRole('heading', { level: 1, name: 'Gallery' })).toBeVisible()
  await expect(page.getByLabel('Theme')).toHaveCount(0)
  expect(await drawn(page, 'dark', 'fern')).toEqual([])

  // Every icon drawn, one to each name the gallery lists (its unit test holds the list to the
  // registry), and none fetched: nothing but the app's own files.
  const names = await page.locator('.icons code').count()
  expect(names).toBeGreaterThanOrEqual(6)
  await expect(page.locator('.icons svg')).toHaveCount(names)
  const own = new URL(server.url).origin
  expect(fetched.length).toBeGreaterThan(2)
  expect(fetched.filter((url) => new URL(url).origin !== own || url.endsWith('.svg'))).toEqual([])

  // Reset: the app's own look, and kept so over a reload.
  await page.getByRole('link', { name: 'The look is chosen in Settings, under Display.' }).click()
  await expect(reset).toBeEnabled()
  await reset.click()
  await expect(page.getByLabel('Theme')).toHaveValue('system')
  await expect(page.getByLabel('Accent')).toHaveValue('magenta')
  expect(await root(page)).toEqual({ accent: 'magenta' })
  await expect(reset).toBeDisabled()
  await page.reload()
  await expect(page.getByLabel('Accent')).toHaveValue('magenta')
  expect(await root(page)).toEqual({ accent: 'magenta' })
  expect(await drawn(page, 'light', 'magenta')).toEqual([])
})

test('System follows the computer while the page is open, and a theme named does not', async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: 'light' })
  await page.goto('/#/settings/display')
  await expect(page.getByText('In use: light')).toBeVisible()
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect(page.getByText('In use: dark')).toBeVisible()
  expect(await drawn(page, 'dark', 'magenta')).toEqual([])

  await page.getByLabel('Theme').selectOption('light')
  await page.emulateMedia({ colorScheme: 'light' })
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect(page.getByText('In use: light')).toBeVisible()
  expect(await drawn(page, 'light', 'magenta')).toEqual([])

  await page.getByLabel('Theme').selectOption('system')
  await expect(page.getByText('In use: dark')).toBeVisible()
  expect(await drawn(page, 'dark', 'magenta')).toEqual([])
})

test("the first frame is in the kept look, with the app's script held back", async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' })
  await page.goto('/#/settings/display')
  await page.getByLabel('Theme').selectOption('dark')
  await page.getByLabel('Accent').selectOption('hunter')

  const held: Route[] = []
  let holding = true
  await page.route('**/*.js', (route) => (holding ? held.push(route) : route.continue()))
  await page.reload({ waitUntil: 'commit' })
  // The stylesheet read, and the app's script asked for but not given.
  await page.waitForFunction(() =>
    [...document.styleSheets].some((sheet) => sheet.cssRules.length > 0),
  )
  await expect.poll(() => held.length, "the app's script, asked for").toBeGreaterThan(0)
  expect(await page.locator('#app').innerHTML()).toBe('')
  expect(await root(page)).toEqual({ theme: 'dark', accent: 'hunter' })
  expect(await drawn(page, 'dark', 'hunter')).toEqual([])

  holding = false
  for (const route of held) await route.continue()
  await expect(page.getByRole('heading', { level: 1, name: 'Settings' })).toBeVisible()
  expect(await drawn(page, 'dark', 'hunter')).toEqual([])
})
