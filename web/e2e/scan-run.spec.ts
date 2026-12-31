// Covers: src/features/scan/, src/app/router.ts, src/ui/time.ts
// A scan run from the Scan tab in Chromium (P4.07b), against a real server's simulated
// instrument: three planes to their end, the dataset the one the server has, opened in the
// Gallery; three straightened, into two datasets (P5.06d); an area paused, which holds the stage and the tile, through the page loaded again,
// resumed and cancelled, its tiles kept as the server says, no plan asked for meanwhile; one
// started elsewhere followed; the tile an alarm stops it at, and why; and the tab passing axe in
// both themes as a scan is paused, done and failed.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { choose, field, planned, scanInto, scanTab, type } from './scan.ts'

const run = (page: Page) => page.locator('[data-run]')
const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })

/** Waits until the run stands as `how`. */
const stands = (page: Page, how: string) =>
  expect(run(page)).toHaveAttribute('data-run', how, { timeout: 60_000 })

/** Presses Start until it takes: it waits while the plan is asked again, as what it is made from
 * is read. */
async function start(page: Page) {
  const taken = run(page).or(field(page, 'project').locator('.error'))
  await expect(async () => {
    if ((await taken.count()) === 0) await button(page, 'Start the scan').press('Enter')
    await expect(taken).toBeVisible({ timeout: 1_000 })
  }).toPass({ timeout: 20_000 })
}

/** How many tiles, or planes, `which` draws: those taken, or the one marked. */
const drawn = async (page: Page, which: string) =>
  ((await page.locator(`[${which}]`).getAttribute('d')) ?? '').match(/M/g)?.length ?? 0

interface Dataset {
  id: string
  name: string
  frames: number
  complete: boolean
}
const datasets = (url: string, project: string) =>
  act(new Api(url), '/datasets/list', { project }) as Promise<Dataset[]>

/** An area of 20 tiles, planned. */
async function area(page: Page) {
  await type(page, 'area.x1', '2500')
  await type(page, 'area.y1', '2250')
  await planned(page)
}

test('three planes are taken to their end, and their dataset opened in the Gallery', async ({
  page,
  server,
}) => {
  await scanInto(page, server.url, 'Liver')
  await choose(page, 'pattern', 'A z range')
  await type(page, 'range.from', '1000')
  await type(page, 'range.to', '1004')
  await type(page, 'range.step', '2')
  await field(page, 'name').locator('input').fill('Through focus')
  await planned(page)
  await start(page)
  await stands(page, 'succeeded')
  await expect(run(page)).toContainText('Done: 3 planes in')
  await expect(run(page)).toContainText('as “Through focus” in Liver.')
  expect(await drawn(page, 'data-taken')).toBe(3)
  const [made, ...others] = await datasets(server.url, 'Liver')
  expect(others).toEqual([])
  expect(made).toMatchObject({ name: 'Through focus', frames: 3, complete: true })
  await page.getByRole('link', { name: 'Open in the Gallery' }).click()
  await expect(page).toHaveURL(new RegExp(`#/gallery/${made!.id}$`))
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Gallery')
  // Come back to, it is still said, until it is put away.
  await page.getByRole('link', { name: 'Scan' }).click()
  await stands(page, 'succeeded')
  await button(page, 'Back to the plan').click()
  await planned(page)
  await expect(run(page)).toHaveCount(0)
})

test('straightened, a scan is planned longer and makes two datasets, its raw beside it', async ({
  page,
  server,
}) => {
  await scanInto(page, server.url, 'Liver')
  await choose(page, 'pattern', 'Planes here')
  await type(page, 'around.planes', '3')
  await field(page, 'name').locator('input').fill('Shaken')
  await planned(page)
  const asked = page.waitForRequest(
    (r) =>
      r.url().endsWith('/scan/preview') && r.postData()?.includes('"straighten":true') === true,
  )
  await field(page, 'straighten').getByRole('switch').click()
  await asked
  await planned(page)
  await start(page)
  await stands(page, 'succeeded')
  const made = await datasets(server.url, 'Liver')
  expect(made.map((d) => d.name).sort()).toEqual(['Shaken', 'Shaken (raw)'])
  expect(made.every((d) => d.frames === 3 && d.complete)).toBe(true)
})

test('paused, a scan holds its stage and its tile, the page loaded again, then goes on and is cancelled, its tiles kept', async ({
  page,
  server,
}) => {
  const where = async () =>
    (await (await fetch(`${server.url}/stage/position`)).json()) as { x: number; y: number }
  const running = async () =>
    (await (await fetch(`${server.url}/scan/running`)).json()) as {
      tile: { index: number; planned: { x: number; y: number } }
      paused: boolean
    }
  await scanInto(page, server.url, 'Liver')
  await area(page)
  const asked: string[] = []
  page.on('request', (r) => asked.push(new URL(r.url()).pathname))
  await start(page)
  await expect(page.locator('.planned > .said')).toBeFocused()
  await stands(page, 'running')
  await expect(field(page, 'area.x1').locator('input')).toBeDisabled()
  await expect.poll(() => drawn(page, 'data-taken'), { timeout: 60_000 }).toBeGreaterThan(1)
  await button(page, 'Pause').click()
  await stands(page, 'paused')
  await expect(run(page)).toContainText('Paused: the stage holds where it is.')
  expect(asked.filter((path) => path === '/scan/preview')).toEqual([])
  const held = await running()
  const place = await where()
  expect(held.paused).toBe(true)
  expect(await drawn(page, 'data-taken')).toBe(held.tile.index)
  expect(await drawn(page, 'data-mark')).toBe(1)
  // The stage is where the last tile was taken, not at the next.
  expect(place).not.toMatchObject({ x: held.tile.planned.x, y: held.tile.planned.y })
  // Loaded again, the page finds the scan as it was, its plan the server's.
  await page.reload()
  await stands(page, 'paused')
  await expect.poll(() => drawn(page, 'data-taken'), { timeout: 60_000 }).toBe(held.tile.index)
  await expect(run(page)).toContainText(`Tile ${held.tile.index + 1} of 20`)
  expect(await where()).toEqual(place)
  expect((await running()).tile.index).toBe(held.tile.index)
  await button(page, 'Resume').click()
  await expect
    .poll(() => drawn(page, 'data-taken'), { timeout: 60_000 })
    .toBeGreaterThan(held.tile.index)
  await button(page, 'Cancel').click()
  await stands(page, 'cancelled')
  const [kept] = await datasets(server.url, 'Liver')
  expect(kept!.frames).toBeLessThan(20)
  await expect(run(page)).toContainText(`${kept!.frames} tiles of 20 are kept.`)
  expect(await drawn(page, 'data-taken')).toBe(kept!.frames)
  await expect(page.locator('[data-mark]')).toHaveCount(0)
  // The form is the reader's again, and what it changes is planned.
  await type(page, 'area.x1', '2300')
  await planned(page)
  await expect(run(page)).toHaveCount(0)
})

test('an alarm stops a scan started elsewhere, said at the tile it was at', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  await scanTab(page)
  await act(api, '/scan/scan', {
    project: 'Liver',
    name: 'elsewhere',
    pattern: { kind: 'snake', x0: 2000, y0: 2000, x1: 2500, y1: 2250, overlap: 0.1 },
  })
  await stands(page, 'running')
  await expect.poll(() => drawn(page, 'data-taken'), { timeout: 60_000 }).toBeGreaterThan(1)
  await act(api, '/simulation/inject', { imperfection: 'stage_alarm' })
  await stands(page, 'failed')
  const taken = await drawn(page, 'data-taken')
  await expect(run(page)).toContainText(`Failed at tile ${taken + 1} of 20: `)
  await expect(run(page)).toContainText('the stage is in alarm')
  await expect(page.locator('[data-mark="fault"]')).toHaveCount(1)
  expect((await datasets(server.url, 'Liver'))[0]).toMatchObject({ frames: taken })
})

test('without a project, the scan isn’t started, and its field says so', async ({ page }) => {
  await scanTab(page)
  await start(page)
  await expect(field(page, 'project')).toContainText('Choose a project, or make one')
  await expect(button(page, 'New project…')).toBeFocused()
  await expect(run(page)).toHaveCount(0)
  expect(await axeFaults(page)).toEqual([])
})

for (const scheme of ['light', 'dark'] as const) {
  test(`a scan's run passes axe in ${scheme}: paused, done and failed`, async ({
    page,
    server,
  }) => {
    const api = new Api(server.url)
    await page.emulateMedia({ colorScheme: scheme })
    await scanInto(page, server.url, 'Liver')
    await area(page)
    await start(page)
    await stands(page, 'running')
    await button(page, 'Pause').click()
    await stands(page, 'paused')
    expect(await axeFaults(page)).toEqual([])
    await act(api, '/simulation/inject', { imperfection: 'stage_alarm' })
    await button(page, 'Resume').click()
    await stands(page, 'failed')
    expect(await axeFaults(page)).toEqual([])
    await act(api, '/stage/home', {})
    await act(api, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
    await button(page, 'Back to the plan').click()
    await choose(page, 'pattern', 'Planes here')
    await type(page, 'around.planes', '2')
    await planned(page)
    await start(page)
    await stands(page, 'succeeded')
    expect(await axeFaults(page)).toEqual([])
  })
}
