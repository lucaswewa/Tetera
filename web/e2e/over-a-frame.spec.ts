// Covers: src/features/viewer/layers.ts, src/features/viewer/ViewerPage.vue
// What lies over a frame in Chromium (P4.08b″), against a real server with the fixture extension's
// labels: a result and its labels over a frame, each as strongly as asked; the labels by
// themselves, from the result's page; a pyramid by itself, from its dataset's page; and axe in
// both themes with what lies over a frame shown.
import type { Page } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import type { components } from '../src/api/schema.d.ts'
import media from '../test/media.json' with { type: 'json' }
import { axeFaults } from './axe.ts'
import { installFixture } from './extension.ts'
import { expect, test } from './fixtures.ts'
import { captured, once } from './gallery.ts'
import { removeServer, startServer, type Server } from './server.ts'

const deep = (page: Page) => page.locator('.deep')

const RECIPE = 'labelled'
/** A recipe that develops a frame and keeps labels of it: a whole number for each pixel. */
const labelled = (
  width: number,
  height: number,
): components['schemas']['pipeline_save_recipe_input']['recipe'] => ({
  name: RECIPE,
  inputs: { raw: { kind: 'raw' } },
  nodes: [
    { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
    {
      id: 'show',
      node: 'tetera.display',
      params: { levels: [{ black: 0, white: 4095 }], curve: 'srgb' },
      inputs: { image: 'rgb.image' },
    },
    {
      id: 'labels',
      node: 'fixture.makes',
      params: {
        make: [
          {
            artifact: {
              name: 'labels',
              contents: { kind: 'image', width, height, channels: 1, sample: 'u16' },
            },
            parts: [[0, 'u16', width * height]],
          },
        ],
      },
      inputs: { image: 'show.image' },
    },
  ],
  outputs: { image: 'labels.image' },
})

/** A server with the artifacts' fixture, a capture in Liver, its result by [`RECIPE`], and a pyramid
 * kept with it by the fixture's workflow. */
async function withLabels(): Promise<{ server: Server; source: string }> {
  const first = await startServer()
  try {
    await installFixture(first.url)
  } finally {
    await first.stop()
  }
  const server = await startServer({ folder: first.folder })
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Liver' })
  const source = await captured(api, 'Liver', 'the first')
  const { metadata } = await act(api, '/datasets/get', { id: source.id })
  const { width, height } = metadata.spec
  await act(api, '/pipeline/save_recipe', { recipe: labelled(width, height) })
  await act(api, '/pipeline/run', { dataset: source.id, recipe: RECIPE })
  await once('result', async () => {
    const [found] = await act(api, '/pipeline/results', { dataset: source.id })
    return found === undefined ? undefined : true
  })
  const regions = { ...media.pyramid, dataset: source.id }
  const kept = await act(api, '/workflows/run', {
    workflow: 'fixture.keeps',
    parameters: { acts: [{ regions }] },
  })
  await once('pyramid', async () => {
    const job = await act(api, '/jobs/get', { id: kept.id })
    return job.state === 'succeeded' ? true : undefined
  })
  return { server, source: source.id }
}

const labelledTest = test.extend<object, { labelled: { server: Server; source: string } }>({
  labelled: [
    // Playwright reads a fixture's needs from its first parameter's pattern: here, none.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const made = await withLabels()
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

labelledTest.describe('what lies over a frame', () => {
  // The specs' server is the one with the labels, kept for them all.
  labelledTest.use({ server: async ({ labelled }, use) => use(labelled.server) })
  let server: Server
  let source: string
  labelledTest.beforeEach(({ labelled }) => ({ server, source } = labelled))

  labelledTest(
    'a result and its labels over a frame, each as strongly as asked',
    async ({ page }) => {
      const asked: string[] = []
      page.on('request', (request) => asked.push(request.url()))
      await page.goto(`${server.url}/#/gallery/${source}/view/1`)
      await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
      const layers = page.locator('[data-layer]')
      await expect(layers).toHaveText([/labelled: image\s*A result/, /labels\s*Labels/])
      await layers.nth(1).getByRole('checkbox').click()
      await expect
        .poll(() => asked.some((url) => /\/labels_files\/\d+\/\d+_\d+\.png/.test(url)))
        .toBe(true)
      const strength = page.getByRole('slider', { name: 'How strongly labels is shown' })
      await expect(strength).toHaveAttribute('aria-valuetext', '60 %')
      await strength.focus()
      await page.keyboard.press('End')
      await expect(strength).toHaveAttribute('aria-valuetext', '100 %')
      await layers.nth(0).getByRole('checkbox').click()
      await expect
        .poll(() =>
          asked.some((url) => /\/frames\/0\/image_files\//.test(url) && !url.includes(source)),
        )
        .toBe(true)
    },
  )

  for (const scheme of ['light', 'dark'] as const) {
    labelledTest(`the viewer passes axe in ${scheme}, with what lies over it`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme })
      await page.goto(`${server.url}/#/gallery/${source}/view/1`)
      await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
      await page.locator('[data-layer]').nth(1).getByRole('checkbox').click()
      expect(await axeFaults(page)).toEqual([])
    })
  }

  labelledTest('labels by themselves, from the result’s page', async ({ page }) => {
    const api = new Api(server.url)
    const [result] = await act(api, '/pipeline/results', { dataset: source })
    await page.goto(`${server.url}/#/gallery/${result!.dataset.id}`)
    await page.locator('[data-artifacts]').getByRole('link', { name: 'View it' }).click()
    await expect(page).toHaveURL(/\/view\/[0-9a-f-]{36}$/)
    await expect(
      page.getByRole('heading', { name: 'labels, of frame 1', exact: true }),
    ).toBeVisible()
    await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
    await expect(deep(page)).toHaveAttribute('data-shown', /"labels"/)
  })

  labelledTest('a pyramid by itself, from its dataset’s page', async ({ page }) => {
    const asked: string[] = []
    page.on('request', (request) => asked.push(request.url()))
    await page.goto(`${server.url}/#/gallery/${source}`)
    const mosaic = page.locator('[data-artifacts] li', { hasText: media.pyramid.name })
    await mosaic.getByRole('link', { name: 'View it' }).click()
    await expect(page).toHaveURL(/\/view\/[0-9a-f-]{36}$/)
    await expect(page.getByRole('heading', { name: media.pyramid.name, exact: true })).toBeVisible()
    await expect(deep(page)).toHaveAttribute('aria-busy', 'false')
    expect(asked.some((url) => /\/zoom\/[0-9a-f-]{36}\/image_files\/\d+\/0_0\.jpg/.test(url))).toBe(
      true,
    )
  })
})
