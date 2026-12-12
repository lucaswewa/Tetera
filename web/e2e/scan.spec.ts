// Covers: src/features/scan/, src/api/stage.ts, src/api/calibration.ts, src/ui/NumberField.vue,
// src/ui/time.ts, src/ui/bytes.ts
// The Scan tab in Chromium (P4.07a), against a real server's simulated instrument: an area, a z
// range and planes around here, each set by hand, *Here* among it, and what the page says it will
// take compared with what the server plans for the same request; a corner outside the travel
// refused at its field, and an objective taken off refused in the server's words; the plan asked
// again on coming back to the tab, after a change made meanwhile; the plan drawn (P4.07a′), an
// area's tiles and their way the server's positions in its order, all in sight, and the stage among
// them as it moves, and a z range's planes on their ruler; a project made and chosen, and a name
// refused; what may spoil the scan said while it may (P4.07a″), a nominal pixel size until it is
// calibrated, an objective taken off, a disk too full; and the tab passing axe in both themes, with
// each pattern's fields, its drawing, its warnings and the new project's dialog.

import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { duration } from '../src/ui/time.ts'
import { bytes } from '../src/ui/bytes.ts'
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
  // The debug server's sensor, 912 × 608, two bytes a pixel.
  const held = bytes(count * 912 * 608 * 2)
  await expect(plan(page)).toHaveText(
    `${what}, about ${duration(made.estimate_s)}, ${held} before compression.`,
  )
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

/** The places a path goes through, from its `M`s and `L`s. */
const through = (d: string) =>
  [...d.matchAll(/[ML](-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])] as const)

/** `[found, wanted]` places, the same to a hundredth of a µm, in order. */
function same(
  found: readonly (readonly [number, number])[],
  wanted: readonly (readonly [number, number])[],
) {
  expect(found).toHaveLength(wanted.length)
  found.forEach(([x, y], i) => {
    expect(Math.abs(x - wanted[i]![0]), `${i}: x`).toBeLessThan(0.011)
    expect(Math.abs(y - wanted[i]![1]), `${i}: y`).toBeLessThan(0.011)
  })
}

test('an area is drawn as the server plans it, in its order, with the stage where it is', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await scanTab(page)
  await type(page, 'area.x1', '2250')
  await type(page, 'area.y1', '2100')
  await expect(plan(page)).toContainText('6 tiles, 3 × 2')
  await planned(page)
  const pattern = { kind: 'snake', x0: 2000, y0: 2000, x1: 2250, y1: 2100, overlap: 0.1 } as const
  const made = await act(api, '/scan/preview', { pattern, settle_ms: 50 })
  const places = made.positions.map((p) => [p.x, p.y] as const)
  // A snake: its second row is taken backwards, so the order is the plan's, not the rows'.
  expect(places[3]![0]).toBeGreaterThan(places[5]![0])
  const map = page.locator('[data-map]')
  same(through((await map.locator('[data-route]').getAttribute('d'))!), places)
  const [width, height] = made.field as [number, number]
  same(
    through((await map.locator('[data-tiles]').getAttribute('d'))!),
    places.map(([x, y]) => [x - width / 2, y - height / 2] as const),
  )
  // All of it on the screen, to the right of the form.
  const box = (await map.locator('[data-tiles]').boundingBox())!
  const view = page.viewportSize()!
  const form = (await field(page, 'settle').boundingBox())!
  expect(box.x).toBeGreaterThan(form.x + form.width)
  expect(box.x + box.width).toBeLessThan(view.width)
  expect(box.y + box.height).toBeLessThan(view.height)
  // At the scale of what it covers, across and down.
  const across = places.map(([x]) => x)
  const down = places.map(([, y]) => y)
  const spanned = (of: number[], field: number) => Math.max(...of) - Math.min(...of) + field
  expect(box.width / box.height).toBeCloseTo(spanned(across, width) / spanned(down, height), 1)
  // The stage, moved along +x and +y, goes right and down, as the live view does.
  const stage = map.locator('[data-stage]')
  const before = (await stage.boundingBox())!
  await act(api, '/stage/move_to', { x: 2100, y: 2050, z: 1002 })
  await expect(page.locator('[data-fact="stage"]')).toContainText('2100.0, 2050.0')
  const after = (await stage.boundingBox())!
  const scale = box.width / spanned(across, width)
  expect(after.x - before.x).toBeCloseTo(100 * scale, -1)
  expect(after.y - before.y).toBeCloseTo(50 * scale, -1)
})

test('a z range is drawn as a ruler of the server’s planes, with the stage beside it', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  await scanTab(page)
  await choose(page, 'pattern', 'A z range')
  await type(page, 'range.from', '990')
  await type(page, 'range.to', '1010')
  await type(page, 'range.step', '2')
  await planned(page)
  const made = await act(api, '/scan/preview', {
    pattern: { kind: 'z_range', from: 990, to: 1010, step: 2 },
    settle_ms: 50,
  })
  const ruler = page.locator('[data-ruler]')
  const planes = (await ruler.locator('[data-planes]').getAttribute('d'))!
  const wanted = made.positions.map((p) => (1_000 * (1_010 - p.z)) / 20)
  same(
    through(planes),
    wanted.map((y) => [0, y] as const),
  )
  const stage = ruler.locator('[data-stage]')
  await expect(stage).toHaveText('The stage, 1002.0 µm')
  await act(api, '/stage/move_to', { x: 2000, y: 2000, z: 1030 })
  await expect(stage).toHaveText('The stage is above, at 1030.0 µm')
  await expect(page.locator('[data-map]')).toHaveCount(0)
})

const warning = (page: Page, about: string) => page.locator(`[data-warning="${about}"]`)

test('a project is made and chosen, and a name that can’t be one is refused in the server’s words', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  const names = async () =>
    ((await (await fetch(`${server.url}/datasets/projects`)).json()) as { name: string }[]).map(
      (p) => p.name,
    )
  await scanTab(page)
  const project = field(page, 'project').getByRole('combobox')
  await expect(project).toBeDisabled()
  await expect(project).toHaveText('None yet')
  const make = page.getByRole('button', { name: 'New project…' })
  await make.click()
  const dialog = page.getByRole('dialog', { name: 'New project' })
  const name = dialog.getByRole('textbox', { name: 'Its name' })
  await expect(name).toBeFocused()
  await name.fill('liver/2026')
  await name.press('Enter')
  await expect(field(page, 'newProject')).toContainText('1 to 64 letters, digits, spaces')
  await expect(name).toHaveAttribute('aria-invalid', 'true')
  expect(await names()).toEqual([])
  await name.fill('Liver 2026')
  await dialog.getByRole('button', { name: 'Make it' }).click()
  await expect(dialog).toHaveCount(0)
  await expect(make).toBeFocused()
  await expect(project).toHaveText('Liver 2026')
  expect(await names()).toEqual(['Liver 2026'])
  // The same again is refused, and what was chosen is let be.
  await make.click()
  await name.fill('Liver 2026')
  await name.press('Enter')
  await expect(field(page, 'newProject')).toContainText('a project named "Liver 2026" exists')
  await name.press('Escape')
  await expect(dialog).toHaveCount(0)
  // One made elsewhere is there to choose, and both choices stay as the tab is left.
  await act(api, '/datasets/create_project', { name: 'Skin' })
  await expect(async () => {
    await project.click()
    const skin = page.getByRole('option', { name: 'Skin' })
    const there = await skin.isVisible()
    await (there ? skin.click() : page.keyboard.press('Escape'))
    expect(there).toBe(true)
  }).toPass({ timeout: 30_000 })
  await field(page, 'name').locator('input').fill('Slide 4')
  await page.getByRole('link', { name: 'Control' }).click()
  await page.getByRole('link', { name: 'Scan' }).click()
  await expect(project).toHaveText('Skin')
  await expect(field(page, 'name').locator('input')).toHaveValue('Slide 4')
})

test('what may spoil the scan is said while it may: a nominal pixel size, no objective, a full disk', async ({
  page,
  server,
}) => {
  const api = new Api(server.url)
  // The disk's free space is the test's: as it is, then a byte short of a tile, its scratch
  // folder's as large as ever.
  const tile = 912 * 608 * 2
  let free = tile
  await page.route('**/system/disks', async (route) => {
    const disks = (await (await route.fetch()).json()) as { role: string }[]
    await route.fulfill({ json: disks.map((d) => (d.role === 'data' ? { ...d, free } : d)) })
  })
  await scanTab(page)
  await expect(warning(page, 'nominal')).toContainText("20x's pixel size isn't calibrated")
  await expect(warning(page, 'disk')).toHaveCount(0)
  const job = (await act(api, '/calibration/pixel_size', {})) as { id: string }
  await expect
    .poll(async () => ((await act(api, '/jobs/get', { id: job.id })) as { state: string }).state, {
      timeout: 60_000,
    })
    .toBe('succeeded')
  await expect(warning(page, 'nominal')).toHaveCount(0)
  free = tile - 1
  await expect(warning(page, 'disk')).toContainText(
    "The scan needs 1.06 MiB before compression, and the data's disk has 1.06 MiB free.",
    { timeout: 20_000 },
  )
  await act(api, '/objective/remove', null)
  await planned(page, 'refused')
  // Nothing is planned, so nothing is known to be needed.
  await expect(warning(page, 'disk')).toHaveCount(0)
  await expect(warning(page, 'objective')).toContainText('No objective is fitted')
  await warning(page, 'objective').getByRole('link', { name: 'Control tab' }).click()
  await page.locator('[data-panel="objective"]').getByRole('combobox').click()
  await page.getByRole('option', { name: '20x' }).click()
  await page.getByRole('link', { name: 'Scan' }).click()
  await planned(page)
  await expect(page.locator('[data-warning]').filter({ hasNotText: 'disk' })).toHaveCount(0)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the Scan tab passes axe in ${scheme}, with each pattern's fields`, async ({
    page,
    server,
  }) => {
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
    // A warning with its link, and the dialog with a name refused.
    await act(new Api(server.url), '/objective/remove', null)
    await expect(warning(page, 'objective')).toHaveCount(1)
    expect(await axeFaults(page)).toEqual([])
    await page.getByRole('button', { name: 'New project…' }).click()
    await field(page, 'newProject').locator('input').press('Enter')
    await expect(field(page, 'newProject').locator('input')).toHaveAttribute('aria-invalid', 'true')
    expect(await axeFaults(page)).toEqual([])
  })
}
