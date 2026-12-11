// Covers: src/features/jobs/, src/app/StatusPanel.vue, src/app/AppShell.vue, test/things.json
// The jobs in Chromium (P4.04b′), against a real server with the fixture extension installed:
// its workflow's end, succeeded and failed, raised once and kept among the last ten with its
// log; a scan running and one queued, shown, and each cancelled from the panel on the server;
// and the panel with jobs passing axe in both themes.
//
// A scan runs until it waits for a frame, and fails after some 30 s on the simulator: long
// enough to be seen running, and cancelled.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { installFixture } from './extension.ts'
import { expect, test } from './fixtures.ts'
import { removeServer, startServer, type Server } from './server.ts'

/** A job, as the server says it. */
type Job = Awaited<ReturnType<typeof act<'/jobs/get'>>>

let server: Server
let api: Api

// A server of each worker's own, with the fixture extension installed, then loaded at the next
// start, as any extension is; the pages go to it.
const it = test.extend<Record<never, never>, { shared: Server }>({
  shared: [
    // Playwright reads a fixture's needs from its first parameter's pattern: here, none.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const first = await startServer()
      try {
        await installFixture(first.url)
      } finally {
        expect(await first.stop(), 'the server stops when asked').toBe(0)
      }
      server = await startServer({ folder: first.folder })
      api = new Api(server.url)
      await act(api, '/datasets/create_project', { name: 'jobs' })
      try {
        await use(server)
      } finally {
        expect(await server.stop(), 'the server stops when asked').toBe(0)
        await removeServer(server)
      }
    },
    { scope: 'worker' },
  ],
  baseURL: async ({ shared }, use) => {
    await use(shared.url)
  },
})

// Nothing left running for the next test: what one started is cancelled, and waited for.
it.afterEach(async () => {
  for (const one of await active()) await act(api, '/jobs/cancel', { id: one.id })
  await expect.poll(async () => (await active()).length, { timeout: 40_000 }).toBe(0)
})

/** The jobs running and queued, as the server says. */
const active = async () => (await (await fetch(`${server.url}/jobs/active`)).json()) as Job[]

/** Job `id`, as the server says. */
const read = (id: string): Promise<Job> => act(api, '/jobs/get', { id })

/** Runs the fixture's workflow, doing `acts`: its job. */
async function workflow(acts: unknown[]): Promise<Job> {
  const started = (await act(api, '/workflows/run', {
    workflow: 'fixture.keeps',
    parameters: { acts },
  })) as Job
  await expect.poll(async () => (await read(started.id)).state).toMatch(/^(succeeded|failed)$/)
  return read(started.id)
}

/** Starts a scan of 31 planes: its job. */
const scan = async () =>
  (await act(api, '/scan/scan', {
    project: 'jobs',
    name: `z-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
    pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
  })) as Job

const panel = (page: Page) => page.locator('#status-panel')
const item = (page: Page, id: string) => panel(page).locator(`[data-job="${id}"]`)

/** The app at Control, Online, its jobs read, and the status panel open. */
async function open(page: Page) {
  await page.goto('/')
  await expect(page.locator('.connection-word')).toHaveAttribute('data-state', 'online')
  await page.locator('nav .status-indicator').click()
  // The jobs known, and the ended read: a job that ends before that first read isn't told.
  await expect(panel(page).locator('.jobs')).not.toContainText(/aren't known|Reading…/)
}

it("a job's end is raised once, and kept among the last ten with its log", async ({ page }) => {
  await open(page)
  const done = await workflow([])
  const notice = page.locator('.notice', { hasText: 'The job workflow fixture.keeps is done.' })
  await expect(notice).toHaveCount(1)
  const failed = await workflow(['fail'])
  expect(failed.state).toBe('failed')
  await expect(
    page.locator('.notice.failure', { hasText: 'The job workflow fixture.keeps failed: ' }),
  ).toContainText(failed.error ?? '')

  // Newest first among the ended, each with how, and the first's log on asking.
  const ended = panel(page).locator('.jobs li[data-job]')
  await expect(ended.nth(0)).toHaveAttribute('data-job', failed.id)
  await expect(ended.nth(1)).toHaveAttribute('data-job', done.id)
  await expect(item(page, failed.id).locator('.state')).toHaveText('Failed')
  await expect(item(page, failed.id).locator('.why')).toHaveText(failed.error ?? '')
  await expect(item(page, done.id).locator('.state')).toHaveText('Succeeded')
  const log = item(page, done.id).locator('.job-log button')
  await expect(log).toHaveText('Log, 1 line')
  await log.click()
  await expect(item(page, done.id).locator('.job-log li')).toContainText('`fixture.keeps` ended in')
  // Each told once, and kept in the history.
  await expect(
    panel(page).locator('.history li', { hasText: 'The job workflow fixture.keeps is done.' }),
  ).toHaveCount(1)
  await expect(
    panel(page).locator('.history li', { hasText: 'The job workflow fixture.keeps failed:' }),
  ).toHaveCount(1)
})

it('a running job and a queued one show, and Cancel cancels each on the server', async ({
  page,
}) => {
  it.setTimeout(90_000)
  await open(page)
  const running = await scan()
  const queued = await scan()
  await expect(item(page, running.id)).toHaveAttribute('data-state', 'running')
  await expect(item(page, running.id).locator('progress')).toHaveAttribute('max', '1')
  await expect(item(page, running.id).locator('.progress')).toHaveText(/^\d+ %$/)
  await expect(item(page, queued.id)).toHaveAttribute('data-state', 'queued')
  await expect(item(page, queued.id).locator('progress')).toHaveCount(0)

  // The queued one, cancelled at once.
  await item(page, queued.id).getByRole('button', { name: 'Cancel scan' }).click()
  await expect.poll(async () => (await read(queued.id)).state).toBe('cancelled')
  await expect(item(page, queued.id)).toHaveAttribute('data-state', 'cancelled')
  const cancelled = panel(page).locator('.history li', { hasText: 'The job scan was cancelled.' })
  await expect(cancelled).toHaveCount(1)

  // The running one, when it next looks.
  await item(page, running.id).getByRole('button', { name: 'Cancel scan' }).click()
  await expect(item(page, running.id).getByRole('button', { name: 'Cancelling…' })).toBeDisabled()
  await expect
    .poll(async () => (await read(running.id)).state, { timeout: 40_000 })
    .toBe('cancelled')
  await expect(item(page, running.id)).toHaveAttribute('data-state', 'cancelled')
  // Information goes from view after a while; the history keeps each, once.
  await expect(cancelled).toHaveCount(2)
  await expect(panel(page).getByText('None running or queued.')).toBeVisible()
})

for (const scheme of ['light', 'dark'] as const) {
  it(`the panel with jobs passes axe in ${scheme}`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await open(page)
    const done = await workflow([])
    await workflow(['fail'])
    const running = await scan()
    const queued = await scan()
    await expect(item(page, running.id)).toHaveAttribute('data-state', 'running')
    await expect(item(page, queued.id)).toHaveAttribute('data-state', 'queued')
    await item(page, done.id).locator('.job-log button').click()
    await expect(item(page, done.id).locator('.job-log li')).toHaveCount(1)
    await item(page, running.id).getByRole('button', { name: 'Cancel scan' }).hover()
    expect(await axeFaults(page)).toEqual([])
  })
}
