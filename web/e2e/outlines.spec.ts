// Covers: src/features/results/outlines.ts, src/features/results/useOutlines.ts, src/features/results/OutlinesLayer.vue, src/features/results/table.ts, src/features/results/FoundTable.vue, src/features/results/FoundSummary.vue, src/api/media.ts, src/features/viewer/layers.ts, src/app/ViewerRoute.vue
// The outlines found in a frame, in Chromium (P4.10b), against a real server with the fixture
// extension's outlines, a table of them and a report, as `nuclei.find` makes them: offered over
// the frame and drawn, all of them across it, fewer nearer; counted in the view and in the frame;
// one clicked chosen, and none beside them; and axe in both themes with them shown. Their run's
// table and summary under the picture (P4.10b′): a row for each outline; a row centring the view
// on its outline, near enough to see, and choosing it; an outline clicked choosing its row; the
// summary, its Markdown made into a page by the server and served sandboxed (P4.10d), in a frame;
// and axe on the table in both themes.
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'
import { axeFaults } from './axe.ts'
import { installFixture } from './extension.ts'
import { expect, test } from './fixtures.ts'
import { captured, once } from './gallery.ts'
import { removeServer, startServer, type Server } from './server.ts'

const RECIPE = 'found'
/** The outlines made: a grid of them across the frame. */
const ACROSS = 20
const DOWN = 12
const MADE = ACROSS * DOWN

/** Outline `k`'s middle, and its radius, in a frame `width` × `height`. */
function placed(k: number, width: number, height: number) {
  const [dx, dy] = [width / ACROSS, height / DOWN]
  return {
    x: dx * ((k % ACROSS) + 0.5),
    y: dy * (Math.floor(k / ACROSS) + 0.5),
    r: Math.min(dx, dy) / 4,
  }
}

/** A recipe that develops a frame and has the fixture find in it the grid of outlines, numbered
 * from 1, with a table of them, its first column their numbers, and a report that shows both. */
function finding(
  width: number,
  height: number,
): components['schemas']['pipeline_save_recipe_input']['recipe'] {
  const shapes = Array.from({ length: MADE }, (_, k) => {
    const { x, y, r } = placed(k, width, height)
    const points = Array.from({ length: 12 }, (_, j) => {
      const a = (Math.PI * j) / 6
      return [x + r * Math.cos(a), y + r * Math.sin(a)]
    })
    return { at: { shape: 'polygon', points }, label: String(k + 1) }
  })
  const rows = shapes.map((_, k) => [k + 1, placed(k, width, height).x, placed(k, width, height).y])
  const columns = [
    { name: 'nucleus', type: 'integer' },
    { name: 'x', type: 'number', unit: 'px' },
    { name: 'y', type: 'number', unit: 'px' },
  ]
  return {
    name: RECIPE,
    inputs: { raw: { kind: 'raw' } },
    nodes: [
      { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
      {
        id: 'found',
        node: 'fixture.makes',
        params: {
          make: [
            { artifact: { name: 'nuclei', contents: { kind: 'table', columns, rows } } },
            {
              artifact: {
                name: 'outlines',
                contents: { kind: 'annotations', width, height, shapes },
              },
            },
            {
              artifact: {
                name: 'summary',
                contents: { kind: 'report', markdown: '# Found', shows: ['#0', '#1'] },
              },
            },
          ],
        },
        inputs: { image: 'rgb.image' },
      },
    ],
    outputs: { image: 'found.image' },
  }
}

interface Outlined {
  server: Server
  source: string
  width: number
  height: number
  pixel: number | null | undefined
  outlines: string
}

/** A server with the artifacts' fixture, a capture in Kidney, and its outlines found. */
async function withOutlines(): Promise<Outlined> {
  const first = await startServer()
  try {
    await installFixture(first.url)
  } finally {
    await first.stop()
  }
  const server = await startServer({ folder: first.folder })
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Kidney' })
  const source = await captured(api, 'Kidney', 'cortex')
  const { metadata } = await act(api, '/datasets/get', { id: source.id })
  const { width, height, pixel_size_um } = metadata.spec
  await act(api, '/pipeline/save_recipe', { recipe: finding(width, height) })
  await act(api, '/pipeline/run', { dataset: source.id, recipe: RECIPE })
  const result = await once('result', async () => {
    const [found] = await act(api, '/pipeline/results', { dataset: source.id })
    return found
  })
  const artifacts = await act(api, '/datasets/artifacts', { id: result.dataset.id })
  const outlines = artifacts.find(({ info }) => info.kind === 'annotations')!.info.id
  return { server, source: source.id, width, height, pixel: pixel_size_um, outlines }
}

const outlinedTest = test.extend<object, { outlined: Outlined }>({
  outlined: [
    // Playwright reads a fixture's needs from its first parameter's pattern: here, none.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const made = await withOutlines()
      try {
        await use(made)
      } finally {
        expect(await made.server.stop(), 'the server stops when asked').toBe(0)
        await removeServer(made.server)
      }
    },
    { scope: 'worker', timeout: 120_000 },
  ],
})

const canvas = (page: Page) => page.locator('canvas.outlines')
/** How many of the outlines' canvas's pixels are drawn on: read from a copy, as Chromium warns
 * of a canvas read again and again. */
const inked = (page: Page) =>
  canvas(page).evaluate((element: HTMLCanvasElement) => {
    const copy = document.createElement('canvas')
    ;[copy.width, copy.height] = [element.width, element.height]
    const pen = copy.getContext('2d', { willReadFrequently: true })!
    pen.drawImage(element, 0, 0)
    const { data } = pen.getImageData(0, 0, copy.width, copy.height)
    let n = 0
    for (let k = 3; k < data.length; k += 4) if (data[k]! > 0) n++
    return n
  })

/** The viewer at the frame, its outlines chosen over it, and the view's place and scale. */
async function shown(page: Page, { server, source }: Outlined) {
  await page.goto(`${server.url}/#/gallery/${source}/view/1`)
  await expect(page.locator('.deep')).toHaveAttribute('aria-busy', 'false')
  const offered = page.locator('[data-layer="outlines"]')
  await expect(offered).toHaveText(/outlines\s*Outlines/)
  await offered.getByRole('checkbox').click()
  await expect(canvas(page)).toHaveAttribute('data-sets', '1')
}

/** The view as it settles: its place and scale, the same twice 300 ms apart. */
async function settled(page: Page) {
  let last = ''
  await expect
    .poll(
      async () => {
        const now = (await canvas(page).getAttribute('data-view')) ?? ''
        const same = now === last
        last = now
        return same
      },
      { intervals: [300] },
    )
    .toBe(true)
  const [x, y, scale] = last.split(' ').map(Number) as [number, number, number]
  return { x, y, scale }
}

outlinedTest.describe('the outlines found in a frame', () => {
  outlinedTest.use({ server: async ({ outlined }, use) => use(outlined.server) })

  outlinedTest(
    'are all drawn across the frame, fewer nearer, and counted',
    async ({ page, outlined }) => {
      await shown(page, outlined)
      await expect(canvas(page)).toHaveAttribute('data-drawn', String(MADE))
      const { width, height, pixel } = outlined
      const perMm2 = (n: number, area: number) => Math.round(n / area).toLocaleString('en')
      const frameMm2 = pixel ? (width * height * pixel * pixel) / 1e6 : 0
      const inFrame = pixel
        ? `${MADE} in the frame, ${perMm2(MADE, frameMm2)} per mm²`
        : `${MADE} in the frame`
      const density = page.locator('[data-density]')
      await expect(density).toContainText(`outlines: ${MADE} in view`)
      await expect(density).toContainText(inFrame)
      await page.locator('.deep').focus()
      for (let k = 0; k < 3; k++) await page.keyboard.press('+')
      await settled(page)
      const nearer = Number(await canvas(page).getAttribute('data-drawn'))
      expect(nearer).toBeGreaterThan(0)
      expect(nearer).toBeLessThan(MADE / 4)
      await expect(density).not.toContainText(`${MADE} in view`)
      await expect(density).toContainText(inFrame)
      await page.keyboard.press('0')
      await expect(canvas(page)).toHaveAttribute('data-drawn', String(MADE))
    },
  )

  outlinedTest('one clicked is chosen, and none beside them', async ({ page, outlined }) => {
    await shown(page, outlined)
    await page.locator('.deep').focus()
    for (let k = 0; k < 2; k++) await page.keyboard.press('+')
    const { x, y, scale } = await settled(page)
    const box = (await canvas(page).boundingBox())!
    const { width, height, outlines } = outlined
    // The outline at the middle of the view, of those made.
    const [mx, my] = [(box.width / 2 - x) / scale, (box.height / 2 - y) / scale]
    const k = Math.floor((my / height) * DOWN) * ACROSS + Math.floor((mx / width) * ACROSS)
    const at = placed(k, width, height)
    const screen = (fx: number, fy: number) => [box.x + x + fx * scale, box.y + y + fy * scale]
    const before = await inked(page)
    await page.mouse.click(...(screen(at.x, at.y) as [number, number]))
    await expect(canvas(page)).toHaveAttribute('data-chosen', `${outlines}/${k}`)
    // Drawn over the others, not in their place (P4.10b′'s manual run).
    await expect.poll(() => inked(page)).toBeGreaterThanOrEqual(before)
    // Halfway to the next outline across: none.
    const beside = screen(at.x + width / ACROSS / 2, at.y) as [number, number]
    await page.mouse.click(...beside)
    await expect(canvas(page)).not.toHaveAttribute('data-chosen')
  })

  for (const scheme of ['light', 'dark'] as const) {
    outlinedTest(
      `the viewer passes axe in ${scheme}, with outlines shown`,
      async ({ page, outlined }) => {
        await page.emulateMedia({ colorScheme: scheme })
        await shown(page, outlined)
        await expect(page.locator('[data-density]')).toBeVisible()
        expect(await axeFaults(page)).toEqual([])
      },
    )
  }
})

/** What is under the picture, one at a time. */
const under = (page: Page) => page.getByRole('group', { name: 'Under the picture' })

outlinedTest.describe('the table and summary of the run that found them', () => {
  outlinedTest.use({ server: async ({ outlined }, use) => use(outlined.server) })

  outlinedTest(
    'are offered under the picture, a row for each outline, and the summary made into a page',
    async ({ page, outlined }) => {
      await shown(page, outlined)
      await expect(under(page).getByRole('button')).toHaveText([
        'Measurements',
        'nuclei',
        'summary',
      ])
      await under(page).getByRole('button', { name: 'nuclei' }).click()
      const table = page.getByRole('region', { name: 'nuclei', exact: true })
      await expect(page.locator('[data-rows]')).toHaveText(`Rows 1 to 100 of ${MADE}`)
      await expect(table.locator('thead th')).toHaveText(['nucleus', 'x (px)', 'y (px)'])
      await expect(table.locator('tbody tr').first()).toHaveAttribute('data-key', '1')
      // As many rows as outlines drawn across the frame.
      await expect(canvas(page)).toHaveAttribute('data-drawn', String(MADE))
      const served = page.waitForResponse((answer) => answer.url().includes('/api/v1/reports/'))
      await under(page).getByRole('button', { name: 'summary' }).click()
      // Served under a policy that runs nothing and fetches nothing; its heading made one.
      const policy = (await served).headers()['content-security-policy'] ?? ''
      expect(policy).toMatch(/^sandbox allow-same-origin allow-modals; default-src 'none';/)
      const summary = page.frameLocator('iframe[title="summary"]')
      await expect(summary.getByRole('heading', { level: 1 })).toHaveText('Found')
      await expect(page.getByRole('heading', { name: 'summary', exact: true })).toBeAttached()
      await under(page).getByRole('button', { name: 'Measurements' }).click()
      await expect(page.getByRole('heading', { name: 'Measurements' })).toBeVisible()
    },
  )

  outlinedTest(
    'a row centres the view on its outline, near enough to see, and chooses it',
    async ({ page, outlined }) => {
      await shown(page, outlined)
      await under(page).getByRole('button', { name: 'nuclei' }).click()
      await page.getByRole('button', { name: 'The rows after' }).click()
      await page.getByRole('button', { name: 'Show 150 on the picture' }).click()
      const { outlines, width, height } = outlined
      await expect(canvas(page)).toHaveAttribute('data-chosen', `${outlines}/149`)
      const { x, y, scale } = await settled(page)
      const box = (await canvas(page).boundingBox())!
      const at = placed(149, width, height)
      // Its middle in the view's, within a pixel of the frame's; and drawn 64 CSS pixels across.
      expect(Math.abs((box.width / 2 - x) / scale - at.x)).toBeLessThan(1)
      expect(Math.abs((box.height / 2 - y) / scale - at.y)).toBeLessThan(1)
      expect(2 * at.r * scale).toBeCloseTo(64, 0)
      await expect(page.locator('tr[aria-current="true"]')).toHaveAttribute('data-key', '150')
    },
  )

  outlinedTest('an outline clicked chooses its row', async ({ page, outlined }) => {
    await shown(page, outlined)
    await page.locator('.deep').focus()
    for (let k = 0; k < 2; k++) await page.keyboard.press('+')
    const { x, y, scale } = await settled(page)
    const box = (await canvas(page).boundingBox())!
    const { width, height } = outlined
    const [mx, my] = [(box.width / 2 - x) / scale, (box.height / 2 - y) / scale]
    const k = Math.floor((my / height) * DOWN) * ACROSS + Math.floor((mx / width) * ACROSS)
    const at = placed(k, width, height)
    await page.mouse.click(box.x + x + at.x * scale, box.y + y + at.y * scale)
    // Its table shown, at the page of its row.
    await expect(under(page).getByRole('button', { name: 'nuclei' })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await expect(page.locator('tr[aria-current="true"]')).toHaveAttribute('data-key', String(k + 1))
    await expect(page.locator('tr[aria-current="true"]')).toBeInViewport()
  })

  for (const scheme of ['light', 'dark'] as const) {
    outlinedTest(`the table passes axe in ${scheme}, a row chosen`, async ({ page, outlined }) => {
      await page.emulateMedia({ colorScheme: scheme })
      await shown(page, outlined)
      await under(page).getByRole('button', { name: 'nuclei' }).click()
      await page.getByRole('button', { name: 'Show 3 on the picture' }).click()
      await expect(page.locator('tr[aria-current="true"]')).toHaveAttribute('data-key', '3')
      expect(await axeFaults(page)).toEqual([])
    })
  }
})
