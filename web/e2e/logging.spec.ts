// Covers: src/features/logging/, src/ui/VirtualList.vue
// The Logging tab in Chromium (P4.11c), against a real server: the ring's records read on
// opening; a record the server makes arrives at the tail, which the list follows; scrolled up,
// the list holds and counts the records since, and *Follow* takes it back to the end; the
// filters, a level, a target and text, read the log again with them and keep from the tail only
// what they ask for; a record's fields on asking; the log's files to download; and the tab passes
// axe in both themes.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { removeServer, startServer } from './server.ts'

/** What the server logs when its settings are written. */
const CHANGED = 'the settings changed'

const list = (page: Page) => page.getByRole('list', { name: 'Records', exact: true })
const records = (page: Page) => list(page).locator('[data-seq]')
const held = (page: Page) => page.locator('[data-held]')
const field = (page: Page, name: string) => page.locator(`[data-field="${name}"]`)

/** A record made on the server, `n` times: its settings written. */
async function make(api: Api, n = 1) {
  for (let i = 0; i < n; i += 1) await act(api, '/settings/set_log_filter', { filter: null })
}

/** The info records listed, as the tab counts them. */
const infos = (page: Page) => page.locator('.counts [data-level="info"] .count')

/** The info records the server holds: all of them, and those the test made. The server makes
 * its own beside the test's at any time, such as a status changed as WSL's clock drifts (R11). */
async function logged(api: Api): Promise<{ all: number; made: number }> {
  const ring = await api.read('/logs/ring')
  const found = await act(api, '/logs/search', { level: 'info', limit: ring.capacity })
  const all = found.filter(({ record }) => record.level === 'info')
  return { all: all.length, made: all.filter(({ record }) => record.message === CHANGED).length }
}

/** Waits until the tab counts the info records the server holds, and `made` of them are the
 * test's. */
async function counted(page: Page, api: Api, made: number) {
  await expect
    .poll(async () => {
      const held = await logged(api)
      return [Number(await infos(page).textContent()) - held.all, held.made]
    })
    .toEqual([0, made])
}
/** The records the held list says arrived since. */
async function unseen(page: Page): Promise<number> {
  const said = (await held(page).getByRole('status').textContent()) ?? ''
  if (said === 'No new record') return 0
  if (said === 'One new record') return 1
  return Number(/^(\d+) new records$/.exec(said)?.[1] ?? Number.NaN)
}

test('a record made arrives at the tail; scrolled up, the list holds, and follows again', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await page.goto('/#/logging')
  await expect(records(page).first()).toBeVisible()
  await counted(page, api, 0)
  await make(api)
  await counted(page, api, 1)
  const last = records(page).last()
  await expect(last.locator('.message')).toHaveText(CHANGED)
  await expect(last.locator('.target')).toHaveText('tetera_api::settings')
  await expect(last).toBeInViewport()
  // More than the list shows, the newest in view as each arrives. A burst past teta-wot's five
  // notifications a subscriber holds drops some for the page, each with a warning, a record
  // itself: the tab fills the gap.
  await make(api, 40)
  await counted(page, api, 41)
  await expect(records(page).last()).toBeInViewport()
  await expect(records(page).first()).not.toBeInViewport()
  await expect(held(page)).toHaveCount(0)
  // Scrolled to the top, again if a record arrived first and the list followed it: held, and
  // counting.
  await expect(async () => {
    await page.locator('.virtual').evaluate((box) => (box.scrollTop = 0))
    await expect(held(page)).toBeVisible({ timeout: 1_000 })
  }).toPass()
  const since = await unseen(page)
  expect(since).toBeGreaterThanOrEqual(0)
  await make(api, 2)
  await expect.poll(() => unseen(page)).toBeGreaterThanOrEqual(since + 2)
  await expect(records(page).first()).toBeInViewport()
  // A warning stays until it is closed, and may cover Follow: the status Degraded, say, as WSL's
  // clock drifts (R11). Closed, as a person would.
  const close = page.getByRole('button', { name: 'Close the notice' })
  while ((await close.count()) > 0) await close.first().click()
  await held(page).getByRole('button', { name: 'Follow' }).click()
  await expect(held(page)).toHaveCount(0)
  await expect(records(page).last()).toBeInViewport()
  await make(api)
  await counted(page, api, 44)
  await expect(records(page).last()).toBeInViewport()
})

test('the filters read the log again, and keep from the tail only what they ask for', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await make(api, 2)
  const searched: unknown[] = []
  page.on('request', (request) => {
    if (request.method() === 'POST' && new URL(request.url()).pathname === '/logs/search')
      searched.push(request.postDataJSON())
  })
  await page.goto('/#/logging')
  await expect(records(page).first()).toBeVisible()
  await expect.poll(() => searched).toEqual([{ limit: 10_000 }])
  // A target, and the modules inside it.
  await field(page, 'target').getByRole('textbox').fill('tetera_api')
  await expect(records(page).locator('.target')).not.toHaveText([/^(?!tetera_api).*/])
  await expect(records(page).filter({ hasText: CHANGED })).toHaveCount(2)
  await field(page, 'text').getByRole('textbox').fill('SETTINGS CHANGED')
  await expect(records(page)).toHaveCount(2)
  await expect
    .poll(() => searched.at(-1))
    .toEqual({
      target: 'tetera_api',
      text: 'SETTINGS CHANGED',
      limit: 10_000,
    })
  await expect(page.locator('.counts [data-level="info"] .count')).toHaveText('2')
  await make(api)
  await expect(records(page)).toHaveCount(3)
  // A least level: the server's info records not asked for, from the ring or the tail.
  await field(page, 'level').getByRole('combobox').click()
  await page.getByRole('option', { name: 'Warning' }).click()
  await expect(page.getByText('No record is listed: none the filters ask for.')).toBeVisible()
  await expect.poll(() => searched.at(-1)).toMatchObject({ level: 'warn' })
  await make(api)
  await expect(page.locator('.counts [data-level="info"] .count')).toHaveText('0')
  await expect(records(page)).toHaveCount(0)
  // Every level again: the record the tail brought while it wasn't asked for, read again.
  await field(page, 'level').getByRole('combobox').click()
  await page.getByRole('option', { name: 'Every level' }).click()
  await expect(records(page)).toHaveCount(4)
})

test("a record's fields on asking, and the log's files to download", async ({ page }) => {
  const server = await startServer({ log: true })
  try {
    await page.goto(`${server.url}/#/logging`)
    const ok = records(page).filter({ hasText: 'the status is' }).first()
    await ok.click()
    await expect(ok).toHaveAttribute('aria-pressed', 'true')
    const chosen = page.locator('[data-chosen]')
    await expect(chosen.getByRole('heading')).toHaveText(/^Record \d+$/)
    await expect(chosen.locator('[data-fact="target"] dd')).toHaveText('tetera_api::status')
    await expect(chosen.locator('[data-fact="level"] dt')).toHaveText(['Level', 'level'])
    await expect(chosen.locator('[data-fact="time"] dd')).toHaveText(
      /^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/,
    )
    await chosen.getByRole('button', { name: 'Close' }).click()
    await expect(chosen).toHaveCount(0)
    // The log's file, as the server keeps it.
    const file = page.locator('[data-file="tetera.log"]')
    await expect(file.locator('.about')).toHaveText(/^\d.* (B|KiB), written \d{4}-/)
    const [download] = await Promise.all([
      page.waitForEvent('download'),
      file.getByRole('link', { name: 'tetera.log' }).click(),
    ])
    expect(download.suggestedFilename()).toBe('tetera.log')
    const lines = (await download.createReadStream()).toArray().then((parts) =>
      Buffer.concat(parts as Buffer[])
        .toString('utf8')
        .trimEnd()
        .split('\n'),
    )
    for (const line of await lines) expect(() => JSON.parse(line) as unknown, line).not.toThrow()
  } finally {
    await server.stop()
    await removeServer(server)
  }
})

test('the server keeping no files says so', async ({ page }) => {
  await page.goto('/#/logging')
  await expect(page.locator('.files')).toContainText(
    "The server keeps no files: the configuration's [log] file isn't set.",
  )
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Logging tab passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await page.goto('/#/logging')
    await records(page).first().click()
    await expect(page.locator('[data-chosen]')).toBeVisible()
    await page.locator('.virtual').evaluate((box) => (box.scrollTop = 0))
    await records(page).first().focus()
    expect(await axeFaults(page)).toEqual([])
  })
}
