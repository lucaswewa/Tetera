// Covers: src/features/volume/level.ts, src/features/volume/cache.ts, src/features/volume/read.ts, src/features/volume/presets.ts, src/features/volume/render.ts, src/features/volume/VolumePage.vue, src/app/VolumeRoute.vue, src/features/gallery/DatasetFiles.vue
// A volume in 3D, in Chromium (P4.10c), against a real server with the fixture extension's
// volume kept with a capture: opened from its dataset's files, read as one brick and drawn by
// VTK.js on the browser's WebGL2, in software here; turned by a drag and by the keys, and shown
// from in front again as it was; seen through another preset; kept by the page within its
// budget, so opened again it isn't read again; and axe in both themes.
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

/** How many of `picture`'s pixels differ from its corner's, the background: what is drawn. The
 * WebGL canvas itself is read back blank once shown, so its picture is read. */
const drawn = (page: Page, picture: Buffer) =>
  page.evaluate(async (png) => {
    const image = new Image()
    image.src = `data:image/png;base64,${png}`
    await image.decode()
    const copy = document.createElement('canvas')
    ;[copy.width, copy.height] = [image.width, image.height]
    const pen = copy.getContext('2d', { willReadFrequently: true })!
    pen.drawImage(image, 0, 0)
    const { data } = pen.getImageData(0, 0, copy.width, copy.height)
    let n = 0
    for (let k = 0; k < data.length; k += 4) {
      if (Math.abs(data[k]! - data[0]!) + Math.abs(data[k + 1]! - data[1]!) > 8) n++
    }
    return n / (data.length / 4)
  }, picture.toString('base64'))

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

  for (const scheme of ['light', 'dark'] as const) {
    keptTest(`passes axe in ${scheme}`, async ({ page, kept }) => {
      await page.emulateMedia({ colorScheme: scheme })
      await opened(page, kept)
      expect(await axeFaults(page)).toEqual([])
    })
  }
})
