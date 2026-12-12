// Covers: src/features/scan/, src/api/stage.ts, src/ui/NumberField.vue, src/ui/time.ts
// The Scan tab in Chromium (P4.07a), against a real server's simulated instrument: an area, a z
// range and planes around here, each set by hand, *Here* among it, and what the page says it will
// take compared with what the server plans for the same request; a corner outside the travel
// refused at its field, and an objective taken off refused in the server's words; the plan asked
// again on coming back to the tab, after a change made meanwhile; and the tab passing axe in both
// themes, with each pattern's fields.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { duration } from '../src/ui/time.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'

type Request = Parameters<typeof act<'/scan/preview'>>[2]

const field = (page: Page, name: string) => page.locator(`[data-field="${name}"]`)
const plan = (page: Page) => page.locator('[data-plan]')

/** The Scan tab, its first plan made. */
async function scanTab(page: Page) {
  await page.goto('/#/scan')
  await planned(page)
}

/** Waits until the page has the server's answer to what the form says now. */
async function planned(page: Page, how = 'planned') {
  await expect(plan(page)).toHaveAttribute('data-plan', how, { timeout: 20_000 })
}

/** Types `text` into field `name`, and commits it with Enter. */
async function type(page: Page, name: string, text: string) {
  const input = field(page, name).locator('input')
  await input.fill(text)
  await input.press('Enter')
}

const choose = (page: Page, name: string, label: string) =>
  field(page, name).getByRole('button', { name: label, exact: true }).click()

/** Compares what the page says with what the server plans for `request`: its count, which must be
 * `count`, and its time. */
async function compare(page: Page, url: string, request: Request, count: number, what: string) {
  const made = await act(new Api(url), '/scan/preview', request)
  expect(made.positions).toHaveLength(count)
  await expect(plan(page)).toHaveText(`${what}, about ${duration(made.estimate_s)}.`)
}

test('what an area, a z range and planes around here will take is the server’s plan', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await scanTab(page)
  const here = { kind: 'snake', x0: 2000, y0: 2000, x1: 2000, y1: 2000, overlap: 0.1 } as const
  await compare(page, server.url, { pattern: here, settle_ms: 50 }, 1, 'One tile')
  // A corner from where the stage is moved to, and the area's other settings.
  await act(api, '/stage/move_to', { x: 2250, y: 2150, z: 1002 })
  await expect
    .poll(
      async () => ((await (await fetch(`${server.url}/stage/position`)).json()) as { x: number }).x,
    )
    .toBe(2250)
  const taken = page.locator('[data-corner="1"]')
  await expect(async () => {
    await taken.getByRole('button', { name: 'Here' }).click()
    await expect(field(page, 'area.x1').locator('input')).toHaveValue('2250', { timeout: 500 })
  }).toPass()
  await type(page, 'overlap', '20')
  await choose(page, 'autofocus', 'Every few tiles')
  await type(page, 'every', '4')
  await type(page, 'settle', '120')
  await planned(page)
  const area = { ...here, x1: 2250, y1: 2150, overlap: 0.2 }
  const request: Request = {
    pattern: area,
    autofocus: { at: 'every', tiles: 4 },
    settle_ms: 120,
  }
  await compare(page, server.url, request, 9, '9 tiles, 3 × 3')
  await choose(page, 'pattern', 'A z range')
  await type(page, 'range.from', '990')
  await type(page, 'range.to', '1000')
  await type(page, 'range.step', '0.5')
  await choose(page, 'exposure', "The scan's own")
  await type(page, 'exposureMs', '200')
  await planned(page)
  const range = { kind: 'z_range', from: 990, to: 1000, step: 0.5 } as const
  await compare(
    page,
    server.url,
    { pattern: range, settle_ms: 120, exposure_ms: 200 },
    21,
    '21 planes',
  )
  await choose(page, 'pattern', 'Planes here')
  await type(page, 'around.planes', '7')
  await type(page, 'around.step', '2')
  await choose(page, 'exposure', "The live view's")
  await planned(page)
  const around = { kind: 'z_around', planes: 7, step: 2 } as const
  await compare(page, server.url, { pattern: around, settle_ms: 120 }, 7, '7 planes')
})

test('a corner outside the travel is refused at its field, and what the server refuses in its words', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await scanTab(page)
  await type(page, 'area.x1', '100001')
  await expect(field(page, 'area.x1').locator('input')).toHaveAttribute('aria-invalid', 'true')
  await expect(field(page, 'area.x1')).toContainText('At most 100000')
  await planned(page, 'unsettled')
  // Another pattern has no such field: it is planned.
  await choose(page, 'pattern', 'Planes here')
  await planned(page)
  // Planes below the travel, which only the server knows from where the stage is.
  await type(page, 'around.planes', '9001')
  await planned(page, 'refused')
  await expect(plan(page)).toContainText("beyond the stage's travel, 0 to 10000 µm")
  await type(page, 'around.planes', '9')
  await planned(page)
  await act(api, '/objective/remove', null)
  await planned(page, 'refused')
  await expect(plan(page)).toContainText('a scan needs an objective fitted')
})

test('come back to after a change made elsewhere, the plan is what the server plans now, and follows the next', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await scanTab(page)
  await type(page, 'area.x1', '2500')
  await planned(page)
  const pattern = { kind: 'snake', x0: 2000, y0: 2000, x1: 2500, y1: 2000, overlap: 0.1 } as const
  await compare(page, server.url, { pattern, settle_ms: 50 }, 5, '5 tiles, 5 × 1')
  await page.getByRole('link', { name: 'Control' }).click()
  const objective = page.locator('[data-panel="objective"]').getByRole('combobox')
  await expect(objective).toContainText('20x')
  // Half the magnification, twice the field: half as many tiles, about.
  await objective.click()
  await page.getByRole('option', { name: '10x: 10×, NA 0.28' }).click()
  await expect.poll(async () => (await fetch(`${server.url}/objective/fitted`)).json()).toBe('10x')
  await page.getByRole('link', { name: 'Scan' }).click()
  await expect(field(page, 'area.x1').locator('input')).toHaveValue('2500')
  await planned(page)
  await compare(page, server.url, { pattern, settle_ms: 50 }, 3, '3 tiles, 3 × 1')
  await type(page, 'area.x1', '3000')
  await planned(page)
  await compare(
    page,
    server.url,
    { pattern: { ...pattern, x1: 3000 }, settle_ms: 50 },
    5,
    '5 tiles, 5 × 1',
  )
  await act(api, '/objective/remove', null)
  await planned(page, 'refused')
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Scan tab passes axe in ${scheme}, with each pattern's fields`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await scanTab(page)
    await choose(page, 'autofocus', 'Every few tiles')
    await choose(page, 'exposure', "The scan's own")
    await planned(page)
    expect(await axeFaults(page)).toEqual([])
    for (const pattern of ['A z range', 'Planes here']) {
      await choose(page, 'pattern', pattern)
      await planned(page)
      expect(await axeFaults(page)).toEqual([])
    }
    await type(page, 'settle', '-1')
    await planned(page, 'unsettled')
    expect(await axeFaults(page)).toEqual([])
  })
}
