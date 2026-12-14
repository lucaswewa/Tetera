// Covers: src/features/volume/surface.ts, src/features/volume/relief.ts, src/features/volume/keys.ts, src/features/volume/CameraControls.vue, src/features/volume/SurfacePage.vue, src/app/SurfaceRoute.vue, src/features/gallery/DatasetFiles.vue, src/features/gallery/details.ts
// A depth map as a surface, in Chromium (P4.10c″), against a real server with the fixture
// extension's image of one channel of floats kept with a capture, as `depth.map` keeps a depth
// map: opened from its dataset's files, read whole through the volume routes as a volume of one
// plane, its mesh built by the page and drawn by VTK.js on the browser's WebGL2, in software here;
// its image below it through the same colours; exaggerated by the slider, and drawn taller;
// turned by the keys, and shown from above again as it was; without WebGL2, the image alone and
// why; and axe in both themes.
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { installFixture } from './extension.ts'
import { expect, test } from './fixtures.ts'
import { captured, once } from './gallery.ts'
import { removeServer, startServer, type Server } from './server.ts'

/** The map made: 48 × 32 pixels, 500 µm each, its heights the fixture's `7 i`, µm: from 0 to
 * 10,745, rising a row at a time. */
const [WIDTH, HEIGHT] = [48, 32]

interface Kept {
  server: Server
  dataset: string
  map: string
}

/** A server with the artifacts' fixture, a capture in Kidney, and a map kept with it. */
async function withMap(): Promise<Kept> {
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
  const contents = {
    kind: 'image',
    width: WIDTH,
    height: HEIGHT,
    channels: 1,
    sample: 'f32',
    pixel_size_um: 500,
  }
  const make = {
    artifact: { name: 'depth', dataset: source.id, contents },
    parts: [[0, 'f32', WIDTH * HEIGHT]],
  }
  const started = await act(api, '/workflows/run', {
    workflow: 'fixture.keeps',
    parameters: { acts: [{ make }] },
  })
  const map = await once('map', async () => {
    const job = await act(api, '/jobs/get', { id: started.id })
    if (job.state === 'failed' || job.state === 'cancelled') throw new Error(JSON.stringify(job))
    return job.state === 'succeeded' ? (job.result as { result: string[] }).result[0] : undefined
  })
  return { server, dataset: source.id, map }
}

const keptTest = test.extend<object, { kept: Kept }>({
  kept: [
    // Playwright reads a fixture's needs from its first parameter's pattern: here, none.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const made = await withMap()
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

const stage = (page: Page) => page.locator('.stage')
const fact = (page: Page, name: string) => page.locator(`[data-fact="${name}"]`)

/** The map opened from its dataset's files, and its image painted. */
async function opened(page: Page, { server, dataset, map }: Kept) {
  await page.goto(`${server.url}/#/gallery/${dataset}`)
  await page.locator('[data-artifacts]').getByRole('link', { name: 'In 3D' }).click()
  await expect(page).toHaveURL(new RegExp(`/surface/${map}$`))
  await expect(page.getByRole('heading', { name: 'depth', exact: true })).toBeVisible()
  await expect(page.locator('.map canvas')).toHaveAttribute('data-drawn', map)
}

/** The stage's focus ring, and the notices that may come over it, hidden in its pictures. */
const SURFACE_ONLY =
  '.stage { outline: none !important; } .notices { visibility: hidden !important; }'

/** The stage as drawn, once two looks 200 ms apart are the same. */
async function look(page: Page): Promise<Buffer> {
  let last: Buffer = Buffer.alloc(0)
  await expect
    .poll(
      async () => {
        const now = await stage(page).screenshot({ style: SURFACE_ONLY })
        const same = now.equals(last)
        last = now
        return same
      },
      { intervals: [200] },
    )
    .toBe(true)
  return last
}

/** The share of `picture`'s pixels that differ from its corner's, the background: what is drawn;
 * and how tall it is, from its highest to its lowest drawn pixel, as a share of the picture's
 * height. The WebGL canvas itself is read back blank once shown, so its picture is read. */
const measured = (page: Page, picture: Buffer) =>
  page.evaluate(async (png) => {
    const image = new Image()
    image.src = `data:image/png;base64,${png}`
    await image.decode()
    const copy = document.createElement('canvas')
    ;[copy.width, copy.height] = [image.width, image.height]
    const pen = copy.getContext('2d', { willReadFrequently: true })!
    pen.drawImage(image, 0, 0)
    const { data } = pen.getImageData(0, 0, copy.width, copy.height)
    let [n, top, bottom] = [0, Infinity, -Infinity]
    for (let k = 0; k < data.length; k += 4) {
      if (Math.abs(data[k]! - data[0]!) + Math.abs(data[k + 1]! - data[1]!) > 8) {
        n++
        const row = Math.floor(k / 4 / copy.width)
        top = Math.min(top, row)
        bottom = Math.max(bottom, row)
      }
    }
    return { part: n / (data.length / 4), tall: (bottom - top + 1) / copy.height }
  }, picture.toString('base64'))

/** The image's first and last pixels, red, green, blue and alpha. */
const ends = (page: Page) =>
  page.evaluate(() => {
    const canvas = document.querySelector<HTMLCanvasElement>('.map canvas')!
    // Read from a copy, once: the browser warns when one canvas is read back again and again.
    const copy = document.createElement('canvas')
    ;[copy.width, copy.height] = [canvas.width, canvas.height]
    const pen = copy.getContext('2d', { willReadFrequently: true })!
    pen.drawImage(canvas, 0, 0)
    const { width, height, data } = pen.getImageData(0, 0, copy.width, copy.height)
    const last = (width * height - 1) * 4
    return {
      size: [width, height],
      first: [...data.subarray(0, 4)],
      last: [...data.subarray(last, last + 4)],
    }
  })

keptTest.describe('a depth map as a surface', () => {
  keptTest.use({ server: async ({ kept }, use) => use(kept.server) })

  keptTest('opens from its dataset’s files, read whole, and is drawn', async ({ page, kept }) => {
    const bricks: string[] = []
    page.on('request', (request) => {
      if (request.url().includes('/brick')) bricks.push(new URL(request.url()).search)
    })
    await opened(page, kept)
    await expect(stage(page)).toHaveAttribute('aria-busy', 'false')
    await expect(stage(page).locator('canvas')).toBeVisible()
    expect(bricks).toEqual([`?voxels=${WIDTH * HEIGHT}&raw=true`])
    await expect(fact(page, 'size')).toHaveText('48 × 32 pixels')
    await expect(fact(page, 'pixel')).toHaveText('500 µm')
    await expect(fact(page, 'heights')).toHaveText('0 to 10745 µm')
    await expect(fact(page, 'gaps')).toHaveText('0 pixels, 0.0 %')
    await expect(fact(page, 'mesh')).toHaveText('a point every 1 pixels, 1457 squares')
    // A plane, steep: 8 mm across against heights over 10.7 mm, so not exaggerated.
    await expect(page.getByRole('slider', { name: 'Heights exaggerated' })).toHaveValue('1')
    const drawn = await measured(page, await look(page))
    expect(drawn.part, 'the surface is drawn').toBeGreaterThan(0.05)
    expect(drawn.part, 'within the stage').toBeLessThan(0.95)
  })

  keptTest('shows the map beside it, through the same colours', async ({ page, kept }) => {
    await opened(page, kept)
    // Cool to warm: its lowest, the first pixel, blue; its highest, the last, red.
    expect(await ends(page)).toEqual({
      size: [WIDTH, HEIGHT],
      first: [59, 77, 191, 255],
      last: [181, 5, 38, 255],
    })
    await page.getByRole('combobox', { name: 'Colours' }).click()
    await page.getByRole('option', { name: 'Grey' }).click()
    await expect.poll(async () => (await ends(page)).first).toEqual([0, 0, 0, 255])
    expect((await ends(page)).last).toEqual([255, 255, 255, 255])
  })

  keptTest('is drawn taller, exaggerated', async ({ page, kept }) => {
    await opened(page, kept)
    const first = await measured(page, await look(page))
    const slider = page.getByRole('slider', { name: 'Heights exaggerated' })
    await slider.focus()
    await page.keyboard.press('End')
    await expect(slider).toHaveAttribute('aria-valuetext', '× 100')
    // The whole kept in view as the camera was: a hundred times taller, it fills more of it.
    const taller = await measured(page, await look(page))
    expect(taller.tall, 'exaggerated, it is drawn taller').toBeGreaterThan(first.tall)
  })

  keptTest(
    'is turned by the keys, and shown from above again as it was',
    async ({ page, kept }) => {
      await opened(page, kept)
      const before = await look(page)
      await stage(page).focus()
      await page.keyboard.press('Shift+ArrowLeft')
      const turned = await look(page)
      expect(turned.equals(before), 'turned, it is drawn otherwise').toBe(false)
      await page.keyboard.press('0')
      expect((await look(page)).equals(before), 'from above again, as it was').toBe(true)
    },
  )

  for (const scheme of ['light', 'dark'] as const) {
    keptTest(`passes axe in ${scheme}`, async ({ page, kept }) => {
      await page.emulateMedia({ colorScheme: scheme })
      await opened(page, kept)
      await expect(stage(page)).toHaveAttribute('aria-busy', 'false')
      expect(await axeFaults(page)).toEqual([])
    })
  }
})

keptTest.describe('a depth map without WebGL2', () => {
  keptTest.use({ server: async ({ kept }, use) => use(kept.server) })

  keptTest('shows its image alone, and says why', async ({ page, kept }) => {
    // As a browser without WebGL2 answers.
    await page.addInitScript(() => {
      const given = HTMLCanvasElement.prototype.getContext
      HTMLCanvasElement.prototype.getContext = function (
        this: HTMLCanvasElement,
        kind: string,
        ...rest: unknown[]
      ) {
        return kind === 'webgl2' ? null : given.call(this, kind as '2d', ...(rest as []))
      } as typeof given
    })
    await opened(page, kept)
    await expect(page.getByRole('note')).toHaveText(
      "This browser has no WebGL2, so the surface can't be drawn: the map is shown as an image alone.",
    )
    await expect(stage(page)).toHaveCount(0)
    expect((await ends(page)).first).toEqual([59, 77, 191, 255])
    await expect(fact(page, 'mesh')).toHaveCount(0)
    expect(await axeFaults(page)).toEqual([])
  })
})
