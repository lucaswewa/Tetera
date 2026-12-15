// The axe suite's world (P4.12a′): a server for each worker, holding what every route needs to
// show what it is for: the artifacts' fixture installed; in Kidney, a capture *cortex* with a
// volume and a depth map kept with it and a report made of it, and a burst *the burst*
// developed by a recipe of its own; and a template of its own. Each test opens a page of it in a
// theme and checks it with axe; none changes it, so the tests share it.

import type { Page } from '@playwright/test'
import { act } from '../../src/api/actions.ts'
import { Api } from '../../src/api/client.ts'
import type { components } from '../../src/api/schema.d.ts'
import { installFixture } from '../extension.ts'
import { test as base, expect } from '../fixtures.ts'
import { captured, once } from '../gallery.ts'
import { removeServer, startServer, type Server } from '../server.ts'

/** What the world holds, by its ids. */
export interface World {
  server: Server
  /** The capture *cortex*, of one frame. */
  cortex: string
  /** The burst *the burst*, of three frames. */
  burst: string
  /** What the recipe made of the burst. */
  developed: string
  /** The volume kept with cortex. */
  volume: string
  /** The depth map kept with cortex. */
  depth: string
  /** The report made of cortex. */
  report: string
}

/** The recipe of its own, saved, and run on the burst. */
export const RECIPE = 'developed'
const DEVELOPED: components['schemas']['pipeline_save_recipe_input']['recipe'] = {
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
  ],
  outputs: { image: 'show.image' },
}

/** The template of its own, saved. */
export const TEMPLATE = 'Mine'
/** A stock template, made of cortex. */
export const RECOGNITION = "Recognition's summary"

/** The job `id`'s result, once it has succeeded. */
async function ended(api: Api, id: string): Promise<unknown> {
  return once(`the job ${id}`, async () => {
    const job = await act(api, '/jobs/get', { id })
    if (job.state === 'failed' || job.state === 'cancelled') throw new Error(JSON.stringify(job))
    return job.state === 'succeeded' ? (job.result ?? null) : undefined
  })
}

/** The world made on a server of its own. */
async function made(): Promise<World> {
  const first = await startServer()
  try {
    await installFixture(first.url)
  } finally {
    await first.stop()
  }
  const server = await startServer({ folder: first.folder })
  const api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'Kidney' })
  const cortex = (await captured(api, 'Kidney', 'cortex')).id
  const burst = (await captured(api, 'Kidney', 'the burst', 3)).id
  // A volume, thin as a section's stack, and a depth map, kept with cortex.
  const planes = {
    name: 'stack',
    size: [96, 64, 32],
    channels: 1,
    sample: 'u8',
    dataset: cortex,
    pixel_size_um: 0.5,
    z_step_um: 0.1,
  }
  const contents = { kind: 'image', width: 48, height: 32, channels: 1, sample: 'f32' }
  const make = {
    artifact: { name: 'depth', dataset: cortex, contents: { ...contents, pixel_size_um: 500 } },
    parts: [[0, 'f32', 48 * 32]],
  }
  const kept = await act(api, '/workflows/run', {
    workflow: 'fixture.keeps',
    parameters: { acts: [{ planes }, { make }] },
  })
  const [volume, depth] = ((await ended(api, kept.id)) as { result: string[] }).result
  // The burst developed.
  await act(api, '/pipeline/save_recipe', { recipe: DEVELOPED })
  await ended(api, (await act(api, '/pipeline/run', { dataset: burst, recipe: RECIPE })).id)
  const [result] = await act(api, '/pipeline/results', { dataset: burst })
  // A report made of cortex, and a template of its own.
  const report = (await ended(
    api,
    (await act(api, '/reports/make', { template: RECOGNITION, dataset: cortex })).id,
  )) as { artifact: string }
  await act(api, '/reports/save_template', {
    template: {
      name: TEMPLATE,
      summary: 'A page of its own.',
      title: 'Mine of {name}',
      blocks: [{ kind: 'text', markdown: 'What {name} holds.' }],
    },
  })
  return {
    server,
    cortex,
    burst,
    developed: result!.dataset.id,
    volume: volume!,
    depth: depth!,
    report: report.artifact,
  }
}

/** The specs' fixture, its pages on the world's server rather than a server of each test's. */
export const test = base.extend<object, { world: World }>({
  world: [
    // Playwright reads a fixture's needs from its first parameter's pattern: here, none.
    // eslint-disable-next-line no-empty-pattern
    async ({}, use) => {
      const world = await made()
      try {
        await use(world)
      } finally {
        expect(await world.server.stop(), 'the server stops when asked').toBe(0)
        await removeServer(world.server)
      }
    },
    { scope: 'worker', timeout: 180_000 },
  ],
  baseURL: async ({ world }, use) => {
    await use(world.server.url)
  },
})

export { expect }

/** The two themes, each checked. */
export const SCHEMES = ['light', 'dark'] as const

/** The page in `scheme`: the system's, which the app follows unless told otherwise. */
export async function inScheme(page: Page, scheme: (typeof SCHEMES)[number]): Promise<void> {
  await page.emulateMedia({ colorScheme: scheme })
}

/** Whether the shell's word says the server is online: its pages are then read. */
export async function online(page: Page): Promise<void> {
  await expect(page.locator('.connection-word')).toHaveAttribute('data-state', 'online')
}
