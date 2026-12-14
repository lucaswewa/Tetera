// Covers: src/features/volume/level.ts, src/features/volume/cache.ts, src/features/volume/read.ts, src/features/volume/presets.ts, src/features/volume/render.ts, src/features/volume/slices.ts, src/features/volume/SlicesView.vue, src/features/volume/VolumePage.vue, src/app/VolumeRoute.vue, src/features/gallery/DatasetFiles.vue
// A volume in 3D, in Chromium (P4.10c), against a real server with the fixture extension's
// volume kept with a capture: opened from its dataset's files, read as one brick and drawn by
// VTK.js on the browser's WebGL2, in software here; turned by a drag and by the keys, and shown
// from in front again as it was; seen through another preset; kept by the page within its
// budget, so opened again it isn't read again; and axe in both themes. Its slices (P4.10c′): each
// the slice route's voxels, pixel for pixel; a click on one moving the other two; the box
// clipping the volume; without WebGL2, the slices alone, no brick read, and why; axe on them too.
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { axeFaults } from './axe.ts'
import { installFixture } from './extension.ts'
import { expect, test } from './fixtures.ts'
import { captured, once } from './gallery.ts'
import { removeServer, startServer, type Server } from './server.ts'

/** The volume made: 96 × 64 × 32 voxels of 8 bits, 0.5 µm across and 0.1 µm deep, the fixture's
 * `x + 2y + 3z` modulo 256. As thin as a section's stack, its diagonal takes more of VTK.js's
 * samples than its 1,000. */
const VOLUME = { name: 'stack', size: [96, 64, 32], channels: 1, sample: 'u8' }

interface Kept {
  server: Server
  dataset: string
  volume: string
}

/** A server with the artifacts' fixture, a capture in Kidney, and a volume kept with it. */
async function withVolume(): Promise<Kept> {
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
  const planes = { ...VOLUME, dataset: source.id, pixel_size_um: 0.5, z_step_um: 0.1 }
  const started = await act(api, '/workflows/run', {
    workflow: 'fixture.keeps',
    parameters: { acts: [{ planes }] },
  })
  const volume = await once('volume', async () => {
    const job = await act(api, '/jobs/get', { id: started.id })
    if (job.state === 'failed' || job.state === 'cancelled') throw new Error(JSON.stringify(job))
    return job.state === 'succeeded' ? (job.result as { result: string[] }).result[0] : undefined
  })
  return { server, dataset: source.id, volume }
}

const keptTest = test.extend<object, { kept: Kept }>({
  kept: [
    // Playwright reads a fixture's needs from its first parameter's pattern: here, none.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const made = await withVolume()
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

/** The volume opened from its dataset's files, and drawn. */
async function opened(page: Page, { server, dataset }: Kept) {
  await page.goto(`${server.url}/#/gallery/${dataset}`)
  await page.locator('[data-artifacts]').getByRole('link', { name: 'In 3D' }).click()
  await expect(page).toHaveURL(/\/3d\/[0-9a-f-]{36}$/)
  await expect(stage(page)).toHaveAttribute('aria-busy', 'false')
  await expect(stage(page).locator('canvas')).toBeVisible()
  await expect(page.getByRole('heading', { name: 'stack', exact: true })).toBeVisible()
}

/** The stage's focus ring, and the notices that may come over it, such as WSL's clock drifting,
 * hidden in its pictures: they are of the volume. */
const VOLUME_ONLY =
  '.stage { outline: none !important; } .notices { visibility: hidden !important; }'

/** The stage as drawn, once two looks 200 ms apart are the same. */
async function look(page: Page): Promise<Buffer> {
  let last: Buffer = Buffer.alloc(0)
  await expect
    .poll(
      async () => {
        const now = await stage(page).screenshot({ style: VOLUME_ONLY })
        const same = now.equals(last)
        last = now
        return same
      },
      { intervals: [200] },
    )
    .toBe(true)
  return last
}

/** How many of `picture`'s pixels differ from its corner's, the background: what is drawn, as a
 * share of them all; and how far across the picture they lie, their mean, 0 at its left and 1 at
 * its right. The WebGL canvas itself is read back blank once shown, so its picture is read. */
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
    let [n, across] = [0, 0]
    for (let k = 0; k < data.length; k += 4) {
      if (Math.abs(data[k]! - data[0]!) + Math.abs(data[k + 1]! - data[1]!) > 8) {
        n++
        across += ((k / 4) % copy.width) / copy.width
      }
    }
    return { part: n / (data.length / 4), across: across / n }
  }, picture.toString('base64'))
const drawn = async (page: Page, picture: Buffer) => (await measured(page, picture)).part

/** The figure of the slice across `axis`. */
const slice = (page: Page, axis: string) => page.locator(`.slice[data-axis="${axis}"]`)

/** The slices shown, read where the volume's point lies: at first its middle, 48, 32 and 16. */
async function slicesAt(page: Page, [x, y, z]: number[]) {
  await expect(slice(page, 'x')).toHaveAttribute('data-plane', String(x))
  await expect(slice(page, 'y')).toHaveAttribute('data-plane', String(y))
  await expect(slice(page, 'z')).toHaveAttribute('data-plane', String(z))
}

/** The slice across `axis` as its canvas shows it, each pixel's red, row by row, and the slice
 * route's voxels at `at` of level 0, in the order the view shows them: x across and y down from
 * above, z across and y down along x, x across and z down along y. */
const drawnAndRead = (page: Page, volume: string, axis: string, at: number) =>
  page.evaluate(
    async ({ volume, axis, at }) => {
      const canvas = document.querySelector<HTMLCanvasElement>(`[data-axis="${axis}"] canvas`)!
      // Read from a copy, once: the browser warns when one canvas is read back again and again.
      const copy = document.createElement('canvas')
      ;[copy.width, copy.height] = [canvas.width, canvas.height]
      const pen = copy.getContext('2d', { willReadFrequently: true })!
      pen.drawImage(canvas, 0, 0)
      const { width, height, data } = pen.getImageData(0, 0, copy.width, copy.height)
      const answer = await fetch(`/api/v1/volume/${volume}/slice?axis=${axis}&at=${at}&level=0`)
      const bytes = new Uint8Array(await answer.arrayBuffer())
      const header = new DataView(bytes.buffer)
      const size = [0, 1, 2].map((j) => header.getUint32(12 + 4 * j, true))
      const [across, down] = ({ z: [0, 1], x: [2, 1], y: [0, 2] } as Record<string, number[]>)[
        axis
      ]!
      const read: number[] = []
      for (let v = 0; v < size[down!]!; v++) {
        for (let u = 0; u < size[across!]!; u++) {
          const p = [0, 0, 0]
          ;[p[across!], p[down!]] = [u, v]
          read.push(bytes[64 + (p[2]! * size[1]! + p[1]!) * size[0]! + p[0]!]!)
        }
      }
      return {
        drawn: {
          width,
          height,
          reds: Array.from({ length: width * height }, (_, k) => data[4 * k]!),
        },
        read: { width: size[across!], height: size[down!], reds: read },
      }
    },
    { volume, axis, at },
  )

/** Each of the slices at `planes` drawn as the route reads it, and not all one grey. */
async function drawnAsRead(page: Page, volume: string, planes: number[]) {
  for (const [k, axis] of ['x', 'y', 'z'].entries()) {
    const { drawn, read } = await drawnAndRead(page, volume, axis, planes[k]!)
    expect(drawn, `the slice across ${axis} is the route's`).toEqual(read)
    expect(new Set(read.reds).size).toBeGreaterThan(1)
  }
}

keptTest.describe('a volume in 3D', () => {
  keptTest.use({ server: async ({ kept }, use) => use(kept.server) })

  keptTest(
    'opens from its dataset’s files, read at its finest, and is drawn',
    async ({ page, kept }) => {
      await opened(page, kept)
      const fact = (name: string) => page.locator(`[data-fact="${name}"]`)
      await expect(fact('size')).toHaveText('96 × 64 × 32 voxels')
      // The stage is wider than 96 pixels: the finest level fits.
      await expect(fact('drawn')).toHaveText('level 0, 96 × 64 × 32')
      await expect(fact('voxel')).toHaveText('0.500 × 0.500 × 0.100 µm')
      // The box of the volume, ray-cast: a good part of the stage, not all of it.
      const part = await drawn(page, await look(page))
      expect(part).toBeGreaterThan(0.02)
      expect(part).toBeLessThan(0.9)
    },
  )

  keptTest(
    'turns when dragged and by the keys, and 0 shows it from in front again',
    async ({ page, kept }) => {
      await opened(page, kept)
      const front = await look(page)
      const box = (await stage(page).boundingBox())!
      const [x, y] = [box.x + box.width / 2, box.y + box.height / 2]
      await page.mouse.move(x, y)
      await page.mouse.down()
      await page.mouse.move(x + 120, y + 40, { steps: 8 })
      await page.mouse.up()
      const dragged = await look(page)
      expect(dragged.equals(front), 'a drag turns it').toBe(false)
      await stage(page).focus()
      await page.keyboard.press('0')
      expect((await look(page)).equals(front), '0 shows it from in front, as it opened').toBe(true)
      await page.keyboard.press('Shift+ArrowLeft')
      expect((await look(page)).equals(front), 'an arrow turns it').toBe(false)
      await page.getByRole('button', { name: 'From in front' }).click()
      expect((await look(page)).equals(front)).toBe(true)
    },
  )

  keptTest('is seen through another preset, and another ramp', async ({ page, kept }) => {
    await opened(page, kept)
    const grey = await look(page)
    await page.getByRole('combobox', { name: 'Colours' }).click()
    await page.getByRole('option', { name: 'Hot' }).click()
    const hot = await look(page)
    expect(hot.equals(grey)).toBe(false)
    const dense = page.getByRole('slider', { name: 'Dense from' })
    await dense.focus()
    // From its first place, where the top hundredth is dense, to 40 %.
    await page.keyboard.press('Home')
    for (let k = 0; k < 40; k++) await page.keyboard.press('ArrowRight')
    await expect(dense).toHaveAttribute('aria-valuetext', '40 %')
    expect((await look(page)).equals(hot)).toBe(false)
  })

  keptTest(
    'is kept by the page within its budget, and not read again when opened again',
    async ({ page, kept }) => {
      const bricks: string[] = []
      page.on('request', (request) => {
        if (request.url().includes('/brick')) bricks.push(request.url())
      })
      await opened(page, kept)
      expect(bricks).toHaveLength(1)
      await expect(page.locator('[data-fact="kept"]')).toHaveText('192 KiB of 256 MiB')
      await page.getByRole('link', { name: 'Back to cortex' }).click()
      await page.locator('[data-artifacts]').getByRole('link', { name: 'In 3D' }).click()
      await expect(stage(page)).toHaveAttribute('aria-busy', 'false')
      await expect(stage(page).locator('canvas')).toBeVisible()
      expect(bricks, 'opened again, it is drawn from what the page kept').toHaveLength(1)
      await expect(page.locator('[data-fact="kept"]')).toHaveText('192 KiB of 256 MiB')
    },
  )

  keptTest(
    'shows its slices, each the route’s, and a click on one moves the other two',
    async ({ page, kept }) => {
      await opened(page, kept)
      await page.getByRole('button', { name: 'Slices' }).click()
      await expect(stage(page)).toBeHidden()
      // The views laid out in more than 96 pixels across: the finest level.
      await expect(page.locator('[data-fact="sliced"]')).toHaveText('level 0, 96 × 64 × 32')
      await slicesAt(page, [48, 32, 16])
      await expect(slice(page, 'z').locator('figcaption')).toHaveText('z 17 of 32')
      await drawnAsRead(page, kept.volume, [48, 32, 16])
      // From above, 0.3 across and 0.7 down: x 28.8 of 96, y 44.8 of 64.
      const above = slice(page, 'z').locator('canvas')
      const { width, height } = (await above.boundingBox())!
      await above.click({ position: { x: 0.3 * width, y: 0.7 * height } })
      await slicesAt(page, [28, 44, 16])
      await expect(page.getByRole('slider', { name: 'Across x' })).toHaveAttribute(
        'aria-valuetext',
        '29 of 96',
      )
      await drawnAsRead(page, kept.volume, [28, 44, 16])
      // And the pane's slider, by the keys.
      const across = page.getByRole('slider', { name: 'Across z' })
      await across.focus()
      await page.keyboard.press('End')
      await slicesAt(page, [28, 44, 31])
      await page.getByRole('button', { name: 'In 3D' }).click()
      await expect(stage(page).locator('canvas')).toBeVisible()
      await expect(slice(page, 'z')).toHaveCount(0)
    },
  )

  keptTest('is clipped to its box, a side at a time', async ({ page, kept }) => {
    await opened(page, kept)
    const whole = await look(page)
    const all = await measured(page, whole)
    const to = page.getByRole('slider', { name: 'x to' })
    await to.focus()
    for (let k = 0; k < 50; k++) await page.keyboard.press('ArrowLeft')
    await expect(to).toHaveAttribute('aria-valuetext', '50 %')
    const half = await look(page)
    expect(half.equals(whole)).toBe(false)
    const left = await measured(page, half)
    expect(left.part, 'half of it is clipped away').toBeLessThan(0.8 * all.part)
    // Seen from in front, x runs to the right, as a frame's does: its first half is on the left.
    expect(left.across, 'what is left lies to the left').toBeLessThan(all.across - 0.05)
    await page.keyboard.press('End')
    expect((await look(page)).equals(whole), 'moved back, the whole is drawn again').toBe(true)
  })

  for (const scheme of ['light', 'dark'] as const) {
    keptTest(`passes axe in ${scheme}, its slices too`, async ({ page, kept }) => {
      await page.emulateMedia({ colorScheme: scheme })
      await opened(page, kept)
      expect(await axeFaults(page)).toEqual([])
      await page.getByRole('button', { name: 'Slices' }).click()
      await slicesAt(page, [48, 32, 16])
      expect(await axeFaults(page)).toEqual([])
    })
  }
})

keptTest.describe('a volume without WebGL2', () => {
  keptTest.use({ server: async ({ kept }, use) => use(kept.server) })

  keptTest('shows its slices alone, says why, and reads no brick', async ({ page, kept }) => {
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
    const bricks: string[] = []
    page.on('request', (request) => {
      if (request.url().includes('/brick')) bricks.push(request.url())
    })
    await page.goto(`${kept.server.url}/#/gallery/${kept.dataset}`)
    await page.locator('[data-artifacts]').getByRole('link', { name: 'In 3D' }).click()
    await expect(page.getByRole('note')).toHaveText(
      "This browser has no WebGL2, so the volume can't be drawn in 3D: its slices are shown alone.",
    )
    await slicesAt(page, [48, 32, 16])
    await drawnAsRead(page, kept.volume, [48, 32, 16])
    await expect(page.getByRole('button', { name: 'In 3D' })).toHaveCount(0)
    await expect(stage(page)).toHaveCount(0)
    expect(bricks).toEqual([])
    expect(await axeFaults(page)).toEqual([])
  })
})
