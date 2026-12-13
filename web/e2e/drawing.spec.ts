// Covers: src/features/annotations/, src/app/ViewerRoute.vue, src/features/viewer/layers.ts
// Drawing on the viewer in Chromium (P4.10a′), against a real server: a box dragged on a captured
// frame and measured in µm, the same at another zoom; a polygon by the keys at the crosshair; a
// shape chosen, nudged a frame's pixel, and removed; and the tools passing axe in both themes. The
// shapes kept by the server, back after a reload, a nudge once the keys rest; and the
// measurements' table, its intensities the server's, exported as CSV (P4.10a″).

import { readFile } from 'node:fs/promises'
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { expect, test } from './fixtures.ts'
import { captured } from './gallery.ts'

const deep = (page: Page) => page.locator('.deep')
const panel = (page: Page) => page.getByRole('region', { name: 'Shapes', exact: true })
const tool = (page: Page, name: string) =>
  panel(page).getByRole('group', { name: 'Tool' }).getByRole('button', { name, exact: true })
const row = (page: Page, k: number) => panel(page).locator(`li[data-shape="${k}"]`)
/** Shape `k`'s outline over the picture. */
const outline = (page: Page, k: number) => page.locator(`.shapes [data-shape="${k}"] polygon.line`)
/** Where shape `k`'s outline is in the picture's box, CSS pixels: by its points, as its box on
 * the page has its stroke's width too. */
async function placed(page: Page, k: number) {
  const points = (await outline(page, k).getAttribute('points'))!
    .split(' ')
    .map((one) => one.split(',').map(Number))
  const xs = points.map(([x]) => x!)
  const ys = points.map(([, y]) => y!)
  const [x, y] = [Math.min(...xs), Math.min(...ys)]
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y }
}
/** How many CSS pixels a pixel of the frame spans. */
const scale = async (page: Page) => Number(await deep(page).getAttribute('data-scale'))
/** Until the picture has drawn twice since: it tells where it is as it draws, and a person's
 * next key comes later than that. */
const drawn = (page: Page) =>
  page.evaluate(() => new Promise((go) => requestAnimationFrame(() => requestAnimationFrame(go))))
/** The first number of shape `k`'s measures. */
const measured = async (page: Page, k: number) =>
  Number((await row(page, k).locator('[data-measures]').textContent())!.split(' ')[0])
/** The decimals an area is shown with, a pixel `pixel` µm across. */
const places = (pixel: number) => Math.max(0, Math.ceil(-Math.log10(pixel * pixel)))

/** A frame captured on `server`, opened in the viewer: its pixel's size, µm, its dataset, and the
 * server's API. */
async function opened(page: Page, url: string) {
  const api = new Api(url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const { id } = await captured(api, 'Liver', 'a frame')
  const { metadata } = await act(api, '/datasets/get', { id })
  await page.goto(`/#/gallery/${id}/view/1`)
  await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
  return { pixel: metadata.spec.pixel_size_um!, id, api }
}
/** The measurements' table's rows. */
const rows = (page: Page) =>
  page.getByRole('region', { name: 'The shapes’ measurements' }).locator('tbody tr')
/** The box the server keeps on frame 0 of `id`, if one. */
async function keptBox(api: Api, id: string) {
  const frames = await act(api, '/workspace/annotations', { dataset: id })
  const at = frames.find(({ frame }) => frame === 0)?.shapes[0]?.at
  return at?.shape === 'box' ? at : undefined
}

/** A box dragged from `x`, `y` CSS pixels into the picture, `width` × `height` of them. */
async function dragBox(page: Page, x: number, y: number, width: number, height: number) {
  const box = (await deep(page).boundingBox())!
  await tool(page, 'Box').click()
  await page.mouse.move(box.x + x, box.y + y)
  await page.mouse.down()
  await page.mouse.move(box.x + x + width, box.y + y + height, { steps: 4 })
  await expect(page.locator('[data-drawing]')).toHaveText(
    /^Drawing: [\d.]+ µm², perimeter [\d.]+ µm$/,
  )
  await page.mouse.up()
}

test('a box dragged and a polygon by the keys, measured in µm at any zoom', async ({
  page,
  server,
}) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const { pixel } = await opened(page, server.url)
  const far = await scale(page)

  await dragBox(page, 200, 150, 100, 60)
  await expect(row(page, 0).getByRole('button')).toHaveText('Box 1')
  await expect(row(page, 0).getByRole('button')).toHaveAttribute('aria-pressed', 'true')
  const area = (100 / far) * (60 / far) * pixel ** 2
  expect(Math.abs((await measured(page, 0)) - area)).toBeLessThanOrEqual(0.5 * 10 ** -places(pixel))
  const was = await placed(page, 0)
  expect(was.x).toBeCloseTo(200, 0)
  expect(was.y).toBeCloseTo(150, 0)
  expect(was.width).toBeCloseTo(100, 0)
  expect(was.height).toBeCloseTo(60, 0)

  // Nearer, the box is larger on the page and the same in the frame.
  const before = await page.locator('[data-measures]').first().textContent()
  await deep(page).focus()
  await page.keyboard.press('+')
  await expect.poll(() => scale(page)).toBeCloseTo(far * 1.5, 4)
  const near = await scale(page)
  await expect.poll(async () => (await placed(page, 0)).width).toBeCloseTo(150, 0)
  await expect(page.locator('[data-measures]').first()).toHaveText(before!)

  // A polygon by the keys: a point at the crosshair, the picture moved under it by the arrows.
  await tool(page, 'Polygon').click()
  await deep(page).focus()
  await page.keyboard.press('Space')
  // Shown as the keys are used.
  await expect(page.locator('.shapes .cross')).toBeVisible()
  await page.keyboard.press('ArrowRight')
  await drawn(page)
  await page.keyboard.press('Space')
  await page.keyboard.press('ArrowDown')
  await drawn(page)
  await page.keyboard.press('Space')
  await expect(page.locator('[data-drawing]')).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(row(page, 1).getByRole('button')).toHaveText('Polygon 2')
  // Half of a square 80 CSS pixels a side, the arrows' step.
  const triangle = 0.5 * (80 / near) ** 2 * pixel ** 2
  expect(Math.abs((await measured(page, 1)) - triangle)).toBeLessThanOrEqual(
    0.5 * 10 ** -places(pixel),
  )

  // The box chosen and labelled, nudged a frame's pixel, then ten with Shift, and removed.
  await tool(page, 'Choose').click()
  await row(page, 0).getByRole('button').click()
  await expect(page.locator('.shapes .handle')).toHaveCount(4)
  await panel(page).getByRole('textbox', { name: 'Label' }).fill('a nucleus')
  await expect(page.locator('.shapes [data-shape="0"] text')).toHaveText('a nucleus')
  const at = await placed(page, 0)
  await deep(page).focus()
  await page.keyboard.press('ArrowRight')
  await expect.poll(async () => (await placed(page, 0)).x).toBeCloseTo(at.x + near, 1)
  await page.keyboard.press('Shift+ArrowDown')
  await expect.poll(async () => (await placed(page, 0)).y).toBeCloseTo(at.y + 10 * near, 1)
  await page.keyboard.press('Delete')
  await expect(panel(page).locator('li[data-shape]')).toHaveCount(1)
  await expect(row(page, 0).getByRole('button')).toHaveText('Polygon 2')
  await expect(page.locator('.shapes .handle')).toHaveCount(0)
})

test('a shape dragged by the pointer, and a vertex by its handle', async ({ page, server }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await opened(page, server.url)
  await dragBox(page, 200, 150, 100, 60)
  await tool(page, 'Choose').click()
  const was = await placed(page, 0)
  const box = (await deep(page).boundingBox())!
  // The shape itself, from within it.
  await page.mouse.move(box.x + was.x + 50, box.y + was.y + 30)
  await page.mouse.down()
  await page.mouse.move(box.x + was.x + 90, box.y + was.y + 50, { steps: 4 })
  await page.mouse.up()
  const moved = await placed(page, 0)
  expect(moved.x - was.x).toBeCloseTo(40, 0)
  expect(moved.y - was.y).toBeCloseTo(20, 0)
  expect(moved.width).toBeCloseTo(was.width, 0)
  // Its bottom right corner, outward.
  const handle = (await page.locator('.shapes .handle[data-vertex="2"]').boundingBox())!
  await page.mouse.move(handle.x + handle.width / 2, handle.y + handle.height / 2)
  await page.mouse.down()
  await page.mouse.move(handle.x + handle.width / 2 + 30, handle.y + handle.height / 2 + 10, {
    steps: 4,
  })
  await page.mouse.up()
  const stretched = await placed(page, 0)
  expect(stretched.x).toBeCloseTo(moved.x, 0)
  expect(stretched.width - moved.width).toBeCloseTo(30, 0)
  expect(stretched.height - moved.height).toBeCloseTo(10, 0)
})

test('a box drawn and labelled is kept, back after a reload, measured, and exported', async ({
  page,
  server,
}) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const { pixel, id, api } = await opened(page, server.url)
  const far = await scale(page)
  await dragBox(page, 200, 150, 100, 60)
  const label = panel(page).getByRole('textbox', { name: 'Label' })
  await label.fill('a nucleus')
  // The label's change ends as it is left.
  await label.press('Tab')
  await expect(panel(page).locator('[data-kept]')).toHaveText('Saved.')
  await expect
    .poll(
      async () => (await act(api, '/workspace/annotations', { dataset: id }))[0]?.shapes[0]?.label,
    )
    .toBe('a nucleus')

  // Measured by the server: its area as the panel's, its pixels, each channel's intensity.
  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page).first().locator('th')).toHaveText('a nucleus')
  const cells = rows(page).first().locator('td')
  await expect(cells.nth(0)).toHaveText('Box')
  const area = (100 / far) * (60 / far) * pixel ** 2
  expect(Math.abs(Number(await cells.nth(2).textContent()) - area)).toBeLessThanOrEqual(
    0.5 * 10 ** -places(pixel),
  )
  // The pixels within it: about its area, whole pixels at its edges.
  const within = (100 / far) * (60 / far)
  expect(Math.abs(Number(await cells.nth(3).textContent()) - within) / within).toBeLessThan(0.05)
  expect(Number(await cells.nth(4).textContent())).toBeGreaterThan(0)

  // Back after a reload, where it was.
  await page.reload()
  await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
  await expect(row(page, 0).getByRole('button')).toHaveText('a nucleus')
  const back = await placed(page, 0)
  expect(back.x).toBeCloseTo(200, 0)
  expect(back.width).toBeCloseTo(100, 0)
  await expect(rows(page)).toHaveCount(1)

  // The table as CSV, from its own rows.
  const downloading = page.waitForEvent('download')
  await page.locator('[data-csv]').click()
  const download = await downloading
  expect(download.suggestedFilename()).toBe('measurements-frame-1.csv')
  const [head, line, end] = (await readFile((await download.path())!, 'utf8')).split('\r\n')
  expect(head).toMatch(/^label,kind,length_um,area_um2,pixels,mean(_1)?,std(_1)?/)
  const values = line!.split(',')
  expect(values.slice(0, 2)).toEqual(['a nucleus', 'box'])
  expect(Math.abs(Number(values[3]) - area)).toBeLessThanOrEqual(0.5 * 10 ** -places(pixel))
  expect(end).toBe('')
})

test('a shape nudged by the keys is kept once they rest', async ({ page, server }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const { id, api } = await opened(page, server.url)
  await dragBox(page, 200, 150, 100, 60)
  await expect.poll(() => keptBox(api, id)).toBeDefined()
  const was = (await keptBox(api, id))!
  const at = await placed(page, 0)
  await tool(page, 'Choose').click()
  await deep(page).focus()
  for (let n = 0; n < 3; n += 1) await page.keyboard.press('ArrowRight')
  await expect.poll(async () => (await keptBox(api, id))?.x).toBeCloseTo(was.x + 3, 6)
  await page.reload()
  await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
  await expect
    .poll(async () => (await placed(page, 0)).x)
    .toBeCloseTo(at.x + 3 * (await scale(page)), 1)
})

for (const scheme of ['light', 'dark'] as const) {
  test(`the tools pass axe in ${scheme}`, async ({ page, server }) => {
    await page.emulateMedia({ colorScheme: scheme })
    await opened(page, server.url)
    await dragBox(page, 200, 150, 100, 60)
    await expect(row(page, 0).getByRole('button')).toHaveAttribute('aria-pressed', 'true')
    // The measurements' table among them.
    await expect(rows(page)).toHaveCount(1)
    expect(await axeFaults(page)).toEqual([])
    await tool(page, 'Choose').click()
    await expect(page.locator('.shapes .handle')).toHaveCount(4)
    expect(await axeFaults(page)).toEqual([])
  })
}
