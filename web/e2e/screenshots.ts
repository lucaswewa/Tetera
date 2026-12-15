// `npm run screenshots -- <phase>` (ADR-0036, Q78): the pages a phase names, light and dark,
// 1440 wide and the whole page long, from a server of their own for each theme, into
// docs/m4/notes/img/<phase>-<page>-<theme>.png. Pictures for the notes, not baselines: those are
// P4.12's.

import { chromium, type Page } from '@playwright/test'
import { mkdir } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { installFixture, ownPackage, VIEW, workflowPackage } from './extension.ts'
import { removeServer, startServer, type Server } from './server.ts'

/** A picture: its route, and what is done there first, as opening what floats. */
type Shot = string | { readonly route: string; readonly then: (page: Page) => Promise<void> }

/** The keyboard's focus moved from `before` by `key`, as a reader's would be. */
const tabTo = async (page: Page, before: string, key = 'Tab') => {
  await page.locator(before).focus()
  await page.keyboard.press(key)
}

/** The shell's connection Online. */
const online = async (page: Page) => {
  await page.locator('.connection-word[data-state="online"]').waitFor()
}

/** Closes each notice. One that goes by itself as it is pressed is gone all the same. */
async function closeNotices(page: Page) {
  const close = page.locator('.notice button')
  while ((await close.count()) > 0)
    await close
      .first()
      .click({ timeout: 2_000 })
      .catch(() => undefined)
}

/** Runs action `path` with `input` on the page's server, to its end. */
/** The live view started, if it isn't, and five frames drawn. */
async function streaming(page: Page) {
  const button = page.locator('.live .bar button:enabled').first()
  await button.waitFor()
  if ((await button.textContent())?.includes('Start')) await button.click()
  await page.waitForFunction(
    () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
    null,
    { timeout: 30_000 },
  )
}

/** Types `text` into the field marked `name`, and commits it with Enter. */
async function typeIn(page: Page, name: string, text: string) {
  const input = page.locator(`[data-field="${name}"] input`)
  await input.fill(text)
  await input.press('Enter')
}

/** Autofocus run from the Control tab with the stage at `z`, to its end, its curve in view. */
async function focusing(page: Page, z: number) {
  await page.setViewportSize({ width: 1440, height: 900 })
  await act(page, '/stage/move_to', { x: 2000, y: 2000, z })
  const panel = page.locator('[data-panel="autofocus"]')
  await panel.locator('button:enabled', { hasText: 'Autofocus' }).click()
  await panel.locator('[data-running]').waitFor()
  await panel.locator('[data-running]').waitFor({ state: 'detached', timeout: 60_000 })
  await panel.locator('summary').scrollIntoViewIfNeeded()
  await closeNotices(page)
}

/** A scan started into project *Liver*, made if it isn't there, once `set` has set its form. */
async function scanning(page: Page, set: () => Promise<void>) {
  await page.setViewportSize({ width: 1440, height: 900 })
  await act(page, '/datasets/create_project', { name: 'Liver' })
  await page.reload()
  await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
  await set()
  await page.locator('[data-field="project"]').getByRole('combobox').click()
  await page.getByRole('option', { name: 'Liver' }).click()
  await page.locator('[data-field="name"] input').fill('Slide 4')
  // Pressed until it takes: it waits while the plan is asked again.
  const run = page.locator('[data-run]')
  while ((await run.count()) === 0) {
    await page
      .getByRole('button', { name: 'Start the scan' })
      .click({ timeout: 2_000 })
      .catch(() => undefined)
    await run.waitFor({ timeout: 1_000 }).catch(() => undefined)
  }
}

/** The pointer over the canvas, `x` and `y` its width and height from its middle. */
async function pointAt(page: Page, x: number, y: number) {
  const box = (await page.locator('.live canvas').boundingBox())!
  await page.mouse.move(box.x + box.width * (0.5 + x), box.y + box.height * (0.5 + y))
  await page.locator('.live[data-cursor]').waitFor()
}

/** Waits until field `field`'s input holds `value`. */
async function holding(page: Page, field: string, value: string) {
  await page.waitForFunction(
    ([field, value]) =>
      document.querySelector<HTMLInputElement>(`[data-field="${field}"] input`)?.value === value,
    [field, value] as const,
  )
}

/** Writes property `path` as `value`, as a page does. */
async function put(page: Page, path: string, value: unknown) {
  const written = await page.request.put(new URL(path, page.url()).href, {
    headers: { 'content-type': 'application/json' },
    data: JSON.stringify(value),
  })
  if (!written.ok()) throw new Error(`${path}: ${written.status()} ${await written.text()}`)
}

async function act(page: Page, path: string, input: unknown) {
  const posted = await page.request.post(new URL(path, page.url()).href, {
    headers: { 'content-type': 'application/json' },
    data: JSON.stringify(input),
  })
  const { href } = (await posted.json()) as { href: string }
  for (;;) {
    const { status } = (await (await page.request.get(href)).json()) as { status: string }
    if (status !== 'running' && status !== 'pending') return
    await new Promise((done) => setTimeout(done, 100))
  }
}

/** Calibration's `part` run on the page's server, to its job's end. */
async function calibrated(page: Page, part: string) {
  const { id } = (await outputOf(page, `/calibration/${part}`, {})) as { id: string }
  for (;;) {
    const { state } = (await outputOf(page, '/jobs/get', { id })) as { state: string }
    if (state === 'succeeded') return
    if (state !== 'queued' && state !== 'running') throw new Error(`calibration ${part}: ${state}`)
    await new Promise((done) => setTimeout(done, 200))
  }
}

/** Action `path`'s output, with `input`, on the page's server. */
async function outputOf(page: Page, path: string, input: unknown): Promise<unknown> {
  const posted = await page.request.post(new URL(path, page.url()).href, {
    headers: { 'content-type': 'application/json' },
    data: JSON.stringify(input),
  })
  const { href } = (await posted.json()) as { href: string }
  for (;;) {
    const ran = (await (await page.request.get(href)).json()) as { status: string; output: unknown }
    if (ran.status !== 'running' && ran.status !== 'pending') return ran.output
    await new Promise((done) => setTimeout(done, 100))
  }
}

/** A capture in Liver, and its result by a recipe that makes labels of its frame with the fixture
 * extension: its sample `i` is `7 i`, so each pixel is a label of its own. */
async function labelled(page: Page) {
  await act(page, '/datasets/create_project', { name: 'Liver' })
  await act(page, '/camera/start_streaming', {})
  await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
  await act(page, '/capture/capture', {
    project: 'Liver',
    name: 'Nuclei',
    kind: { kind: 'single' },
  })
  await idle(page)
  const [one] = (await outputOf(page, '/datasets/list', { project: 'Liver' })) as { id: string }[]
  const got = (await outputOf(page, '/datasets/get', { id: one!.id })) as {
    metadata: { spec: { width: number; height: number } }
  }
  const { width, height } = got.metadata.spec
  const recipe = {
    name: 'labelled',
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
  }
  await act(page, '/pipeline/save_recipe', { recipe })
  await act(page, '/pipeline/run', { dataset: one!.id, recipe: 'labelled' })
  await idle(page)
}

/** A capture in Kidney, and its result by a recipe whose fixture finds in it `n` outlines, circles
 * of 20 points in a grid across the frame, numbered from 1; `tabled`, of sizes that differ, with
 * a table of them and a report that shows both. */

/** The summary a run of `shapes` would write: its count, its areas, and a table of them, in
 * Markdown's subset (P4.10d). */
function summaryOf(shapes: readonly { r: number }[]): string {
  const areas = shapes.map(({ r }) => Math.PI * r * r)
  const mean = areas.reduce((sum, area) => sum + area, 0) / areas.length
  const px = (area: number) => area.toFixed(0)
  return [
    '# Nuclei in cortex',
    '',
    `**${shapes.length.toLocaleString('en')}** found, each *outlined* and measured: the table gives each nucleus's middle and area, in pixels.`,
    '',
    '| Area | px² |',
    '|---|---:|',
    `| Least | ${px(Math.min(...areas))} |`,
    `| Mean | ${px(mean)} |`,
    `| Most | ${px(Math.max(...areas))} |`,
    '',
    '- Found by the fixture extension, as `nuclei.find` finds them.',
    '- Drawn over the frame they were found in.',
    '',
  ].join('\n')
}
async function found(page: Page, n: number, { tabled = false } = {}) {
  await act(page, '/datasets/create_project', { name: 'Kidney' })
  await act(page, '/camera/start_streaming', {})
  await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
  await act(page, '/capture/capture', {
    project: 'Kidney',
    name: 'cortex',
    kind: { kind: 'single' },
  })
  await idle(page)
  await act(page, '/camera/stop_streaming', {})
  const [one] = (await outputOf(page, '/datasets/list', { project: 'Kidney' })) as { id: string }[]
  const got = (await outputOf(page, '/datasets/get', { id: one!.id })) as {
    metadata: { spec: { width: number; height: number } }
  }
  const { width, height } = got.metadata.spec
  const across = Math.ceil(Math.sqrt((n * width) / height))
  const [dx, dy] = [width / across, height / Math.ceil(n / across)]
  const shapes = Array.from({ length: n }, (_, k) => {
    const [cx, cy] = [dx * ((k % across) + 0.5), dy * (Math.floor(k / across) + 0.5)]
    const r = Math.min(dx, dy) * (tabled ? 0.2 + 0.015 * ((k * 7) % 10) : 0.3)
    const points = Array.from({ length: 20 }, (_, j) => [
      cx + r * Math.cos((Math.PI * j) / 10),
      cy + r * Math.sin((Math.PI * j) / 10),
    ])
    return { at: { shape: 'polygon', points }, label: String(k + 1), cx, cy, r }
  })
  const table = {
    artifact: {
      name: 'nuclei',
      contents: {
        kind: 'table',
        columns: [
          { name: 'nucleus', type: 'integer' },
          { name: 'x', type: 'number', unit: 'px' },
          { name: 'y', type: 'number', unit: 'px' },
          { name: 'area', type: 'number', unit: 'px²' },
        ],
        rows: shapes.map(({ cx, cy, r }, k) => [k + 1, cx, cy, Math.PI * r * r]),
      },
    },
  }
  const report = {
    artifact: {
      name: 'summary',
      contents: {
        kind: 'report',
        markdown: summaryOf(shapes),
        shows: ['#0', '#1'],
      },
    },
  }
  const outlines = {
    artifact: {
      name: 'outlines',
      contents: {
        kind: 'annotations',
        width,
        height,
        shapes: shapes.map(({ at, label }) => ({ at, label })),
      },
    },
  }
  const recipe = {
    name: 'found',
    inputs: { raw: { kind: 'raw' } },
    nodes: [
      { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
      {
        id: 'found',
        node: 'fixture.makes',
        params: { make: tabled ? [table, outlines, report] : [outlines] },
        inputs: { image: 'rgb.image' },
      },
    ],
    outputs: { image: 'found.image' },
  }
  await act(page, '/pipeline/save_recipe', { recipe })
  await act(page, '/pipeline/run', { dataset: one!.id, recipe: 'found' })
  await idle(page)
}

/** The shell opened on Control, 900 px tall, with the stage homed; then the stage in alarm, as
 * one that hit a limit is: the Status Indicator at Fault, and its notice raised. Its first page
 * is away from the shell, so the level before the alarm is the first it knows, whatever the
 * last picture left. */
async function atFault(page: Page) {
  await act(page, '/stage/home', null)
  await page.goto(new URL('#/control', page.url()).href)
  // The viewport was made as tall as the first page.
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.locator('.status-indicator:is([data-level="ok"], [data-level="degraded"])').waitFor()
  await act(page, '/simulation/inject', { imperfection: 'stage_alarm' })
  await act(page, '/stage/move_by', { dx: 10, dy: 0, dz: 0 })
  await page.locator('.status-indicator[data-level="fault"]').waitFor()
  await page.locator('.notice.failure').waitFor()
}

/** Runs the fixture's workflow, doing `acts`, on the page's server; and waits for its end among
 * the panel's last ten. */
async function workflow(page: Page, acts: string[], state: string) {
  const before = await page.locator(`#status-panel li[data-state="${state}"]`).count()
  await act(page, '/workflows/run', { workflow: 'fixture.keeps', parameters: { acts } })
  await page.locator(`#status-panel li[data-state="${state}"] >> nth=${before}`).waitFor()
}

/** The shell on Control, its status panel open with jobs: a workflow done and one failed, a
 * scan cancelled, and one running with another queued; the first's log open. */
async function withJobs(page: Page) {
  await page.goto(new URL('#/control', page.url()).href)
  await page.setViewportSize({ width: 1440, height: 900 })
  await online(page)
  await page.locator('.status-indicator').click()
  const panel = page.locator('#status-panel')
  await panel.locator('.jobs').getByText('None ended yet.').waitFor()
  await act(page, '/datasets/create_project', { name: 'pictures' })
  const scan = (name: string) =>
    act(page, '/scan/scan', {
      project: 'pictures',
      name,
      pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
    })
  await workflow(page, [], 'succeeded')
  await workflow(page, ['fail'], 'failed')
  await scan('first')
  await scan('second')
  await panel.locator('li[data-state="queued"]').waitFor()
  await panel.getByRole('button', { name: 'Cancel scan' }).nth(1).click()
  await panel.locator('li[data-state="cancelled"]').waitFor()
  await scan('third')
  await panel.locator('li[data-state="queued"]').waitFor()
  await panel.locator('li[data-state="succeeded"] .job-log button').click()
  // The notices closed, read in the panel's history.
  await closeNotices(page)
  await panel.locator('.jobs').evaluate((jobs) => jobs.scrollIntoView({ block: 'start' }))
  await page.mouse.move(0, 0)
}

/** Chooses `option` in the field `name` of a form from a schema. */
async function choosing(page: Page, name: string, option: string): Promise<void> {
  await page.locator(`[data-field="${name}"]`).getByRole('combobox').click()
  await page.getByRole('option', { name: option, exact: true }).click()
}

/** The burst developed by a recipe that needs no calibration: its result. */
async function developed(page: Page): Promise<void> {
  const levels = [{ black: 0, white: 4095 }]
  const recipe = {
    name: 'developed',
    inputs: { raw: { kind: 'raw' } },
    nodes: [
      { id: 'colour', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
      {
        id: 'shown',
        node: 'tetera.display',
        params: { levels, curve: 'srgb' },
        inputs: { image: 'colour.image' },
      },
    ],
    outputs: { image: 'shown.image' },
  }
  await act(page, '/pipeline/save_recipe', { recipe })
  const burst = page.locator('a[data-dataset]', { hasText: 'A burst' })
  const dataset = await burst.getAttribute('data-dataset')
  await act(page, '/pipeline/run', { dataset, recipe: 'developed' })
  await idle(page)
}

/** Liver's datasets, none until it is made. */
const liver = async (page: Page) =>
  ((await outputOf(page, '/datasets/list', { project: 'Liver' })) ?? []) as {
    id: string
    name: string
  }[]

/** Two captures in Liver, and a recipe of the user's for raw frames, `developed`, opened in the
 * Workspace (P4.09b); made once, as a theme's pictures share a server. */
async function runnable(page: Page): Promise<void> {
  if ((await liver(page)).length === 0) await made(page)
  await page.goto(new URL('#/workspace/developed', page.url()).href)
  await page.locator('#recipe-heading').filter({ hasText: 'developed' }).waitFor()
}

async function made(page: Page): Promise<void> {
  await act(page, '/datasets/create_project', { name: 'Liver' })
  await act(page, '/camera/start_streaming', {})
  for (const [i, name] of ['Slide 4', 'Slide 5'].entries()) {
    await act(page, '/stage/move_to', { x: 1500 + 900 * i, y: 2000, z: 1002 })
    await act(page, '/capture/capture', { project: 'Liver', name, kind: { kind: 'single' } })
    await idle(page)
  }
  await act(page, '/pipeline/save_recipe', {
    recipe: {
      name: 'developed',
      summary: 'A raw frame demosaiced, and shown in 8 bits.',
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
    },
  })
}

/** `developed` run on both captures from the editor, both runs done. */
async function ranOnBoth(page: Page): Promise<void> {
  await runnable(page)
  await page.getByRole('button', { name: 'Run on…', exact: true }).click()
  for (const name of ['Slide 4', 'Slide 5'])
    await page.locator(`[data-dataset="${name}"] [role="checkbox"]`).click()
  await page.getByRole('button', { name: 'Run on 2' }).click()
  await page.locator('[data-run][data-state="succeeded"]').nth(1).waitFor()
  await closeNotices(page)
}

/** A burst of four in Kidney, each frame developed and measured, at a white of 4095 and then 2047,
 * as it is saved now; its results opened (P4.09b′). Made once, as a theme's pictures share a
 * server. */
async function measuredTwice(page: Page): Promise<void> {
  const kidney = async () =>
    ((await outputOf(page, '/datasets/list', { project: 'Kidney' })) ?? []) as { id: string }[]
  if ((await kidney()).length === 0) {
    await act(page, '/datasets/create_project', { name: 'Kidney' })
    await act(page, '/camera/start_streaming', {})
    await act(page, '/stage/move_to', { x: 1800, y: 2400, z: 1002 })
    const kind = { kind: 'burst', count: 4 }
    await act(page, '/capture/capture', { project: 'Kidney', name: 'Cortex', kind })
    await idle(page)
    const [cortex] = await kidney()
    for (const white of [4095, 2047]) {
      const show = { levels: [{ black: 0, white }], curve: 'srgb' }
      await act(page, '/pipeline/save_recipe', {
        recipe: {
          name: 'measured',
          summary: 'Each frame developed, and its statistics.',
          inputs: { raw: { kind: 'raw' } },
          nodes: [
            { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
            { id: 'show', node: 'tetera.display', params: show, inputs: { image: 'rgb.image' } },
            { id: 'stats', node: 'tetera.statistics', params: {}, inputs: { image: 'show.image' } },
          ],
          outputs: { image: 'show.image', table: 'stats.table' },
        },
      })
      await act(page, '/pipeline/run', { dataset: cortex!.id, recipe: 'measured', whole: true })
      await idle(page)
    }
  }
  const [cortex] = await kidney()
  await page.goto(new URL(`#/results/${cortex!.id}`, page.url()).href)
  await page.locator('[data-key]').nth(1).waitFor()
}

/** The dataset's thumbnail had, and drawn. */
async function pictured(page: Page): Promise<void> {
  await page.waitForFunction(
    () => (document.querySelector<HTMLImageElement>('[data-open] img')?.naturalWidth ?? 0) > 0,
  )
}

/** Waits for the jobs to end. */
async function idle(page: Page): Promise<void> {
  const active = new URL('/jobs/active', page.url()).href
  while (((await (await page.request.get(active)).json()) as unknown[]).length > 0) {
    await new Promise((done) => setTimeout(done, 100))
  }
}

/** Projects of datasets, captured where the stage is sent, and a short scan. */
async function filled(page: Page) {
  for (const name of ['Liver', 'Skin', 'Tonsil 3']) {
    await act(page, '/datasets/create_project', { name })
  }
  await act(page, '/camera/start_streaming', {})
  const taken = [
    ['Skin', 'a mole', 1],
    ['Liver', 'Slide 4, the left edge', 1],
    ['Liver', 'Slide 4, the middle', 3],
    ['Liver', 'A burst over the vessel', 20],
    ['Liver', 'Slide 5', 1],
    ['Liver', 'Slide 5, refocused', 1],
  ] as const
  for (const [i, [project, name, frames]] of taken.entries()) {
    await act(page, '/stage/move_to', { x: 1500 + 700 * i, y: 2000 + 400 * i, z: 1002 })
    const kind = frames === 1 ? { kind: 'single' } : { kind: 'burst', count: frames }
    await act(page, '/capture/capture', { project, name, kind })
    // A capture is a job: the next waits for it to end.
    await idle(page)
  }
}

/** Dataset `id` exported by the page's server as `format`, of frame `frame`: its bytes. */
async function exportedBytes(page: Page, id: string, format: string, frame?: number) {
  const job = (await outputOf(page, '/datasets/export', { id, format, frame })) as { id: string }
  for (;;) {
    const now = (await outputOf(page, '/jobs/get', { id: job.id })) as {
      state: string
      result: { download: string } | null
    }
    if (now.state === 'succeeded' && now.result)
      return (await page.request.get(new URL(now.result.download, page.url()).href)).body()
    if (now.state === 'failed' || now.state === 'cancelled') throw new Error(`export ${now.state}`)
    await new Promise((done) => setTimeout(done, 100))
  }
}

/** Liver's burst of three, and what was brought into Liver from it: its second frame as PNG, all
 * three as OME-TIFF, and a text, which isn't a picture; each to its end, unless Liver has them. */
async function brought(page: Page) {
  // The shots of one theme share a server: once is enough.
  const listed = (await outputOf(page, '/datasets/list', { project: 'Liver' })) as unknown[] | null
  if ((listed?.length ?? 0) > 0) return
  await act(page, '/datasets/create_project', { name: 'Liver' })
  await act(page, '/camera/start_streaming', {})
  await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
  await act(page, '/capture/capture', {
    project: 'Liver',
    name: 'A burst over the vessel',
    kind: { kind: 'burst', count: 3 },
  })
  await idle(page)
  const [burst] = (await outputOf(page, '/datasets/list', { project: 'Liver' })) as { id: string }[]
  const png = await exportedBytes(page, burst!.id, 'png', 1)
  const tiff = await exportedBytes(page, burst!.id, 'ome_tiff')
  await page.locator('[data-choose]').setInputFiles([
    { name: 'the second frame.png', mimeType: 'image/png', buffer: png },
    { name: 'all three.ome.tif', mimeType: 'image/tiff', buffer: tiff },
    { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('not a picture') },
  ])
  await page.locator('[data-import="imported"]').nth(1).waitFor()
  await page.locator('[data-import="failed"]').waitFor()
  await page.locator('a[data-dataset] img').nth(2).waitFor()
  await idle(page)
}

/** A dataset's card opened, then its first frame in the viewer, shown. */
async function viewing(page: Page, name: string) {
  await page.locator('a[data-dataset]', { hasText: name }).click()
  await page.getByRole('link', { name: 'View', exact: true }).click()
  await shown(page)
}

/** The viewer's frame shown, and no more tiles come over ten frames drawn. */
async function shown(page: Page) {
  await page.locator('.deep[aria-busy="false"]').waitFor({ timeout: 30_000 })
  await page.waitForFunction(
    () =>
      new Promise<boolean>((done) => {
        const tiles = () =>
          performance.getEntriesByType('resource').filter((one) => one.name.includes('_files/'))
            .length
        const before = tiles()
        let n = 0
        const next = () => (++n === 10 ? done(tiles() === before) : requestAnimationFrame(next))
        requestAnimationFrame(next)
      }),
  )
}

/** A z-stack of 21 planes 2 µm apart in Tonsil 3, made the first time: its dataset's id. */
async function zStack(page: Page): Promise<string> {
  // None, and no output, before the project is made.
  const made = (await outputOf(page, '/datasets/list', { project: 'Tonsil 3' })) as
    { id: string }[] | null
  if (made === null || made.length === 0) {
    await act(page, '/datasets/create_project', { name: 'Tonsil 3' })
    await act(page, '/camera/start_streaming', {})
    await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
    const pattern = { kind: 'z_range', from: 982, to: 1022, step: 2 }
    await act(page, '/scan/scan', { project: 'Tonsil 3', name: 'A stack', pattern })
    await idle(page)
    await act(page, '/camera/stop_streaming', {})
  }
  const [stack] = (await outputOf(page, '/datasets/list', { project: 'Tonsil 3' })) as {
    id: string
  }[]
  // Developed without a dark frame or a flat, which a new server lacks: the stock recipe's last two
  // steps.
  await act(page, '/pipeline/save_recipe', { recipe: COLOUR })
  return stack!.id
}

/** The stack's dataset opened, and its `n`-th artifact to see in 3D opened, and drawn. */
async function openedInThreeD(page: Page, n: number) {
  await page.locator('[data-project]', { hasText: 'Tonsil 3' }).click()
  await page.locator('a[data-dataset]', { hasText: 'A stack' }).click()
  await page.locator('[data-artifacts]').getByRole('link', { name: 'In 3D' }).nth(n).click()
  await page.locator('.stage[aria-busy="false"] canvas').waitFor({ timeout: 60_000 })
}

/** The z-stack made into a volume by `volume.make`, its voxels `values`; the stack's dataset
 * opened, and the volume in 3D, turned a little. */
async function inThreeD(page: Page, values: 'colour' | 'absorbance') {
  const stack = await zStack(page)
  await act(page, '/workflows/run', {
    workflow: 'volume.make',
    parameters: { dataset: stack, values, recipe: 'colour' },
  })
  await idle(page)
  await openedInThreeD(page, values === 'colour' ? 0 : 1)
  await page.locator('.stage').focus()
  await page.keyboard.press('Shift+ArrowUp')
  await page.keyboard.press('ArrowLeft')
  await page.keyboard.press('ArrowLeft')
  await page.locator('.status-indicator').waitFor()
  await closeNotices(page)
  await page.locator('h1').focus()
  await page.mouse.move(0, 0)
}

/** The recipe the stack's planes are developed through, to 8-bit colour. */
const COLOUR = {
  name: 'colour',
  inputs: { raw: { kind: 'raw' } },
  nodes: [
    { id: 'rgb', node: 'tetera.demosaic', inputs: { raw: 'raw' } },
    {
      id: 'colour',
      node: 'tetera.colour',
      params: { levels: [0, 1, 2].map(() => ({ black: 0, white: 4095 })), curve: 'srgb' },
      inputs: { image: 'rgb.image' },
    },
  ],
  outputs: { image: 'colour.image' },
}

/** A volume's three slices, read once each where the point is now. */
async function sliced(page: Page) {
  for (const axis of ['x', 'y', 'z']) {
    await page.locator(`.slice[data-axis="${axis}"][data-plane]`).waitFor({ timeout: 60_000 })
  }
}

const PAGES: Record<string, Record<string, Shot>> = {
  'p4.11d': {
    // Its dialog, first, before the next picture's scan would refuse it: the service's restart
    // asked, its command, the dry run, and the seconds left.
    dialog: {
      route: '#/power',
      then: async (page) => {
        await online(page)
        await page.getByRole('button', { name: 'Restart the service…' }).click()
        await page.locator('[data-left]').waitFor()
        await closeNotices(page)
      },
    },
    // The Power tab: the service's restart done as a dry run, and a reboot refused while a scan
    // runs, naming it, *Force it* focused.
    power: {
      route: '#/power',
      then: async (page) => {
        await online(page)
        await page.getByRole('button', { name: 'Restart the service…' }).click()
        await page
          .getByRole('alertdialog')
          .getByRole('button', { name: 'Restart the service' })
          .click()
        await page.locator('[data-action="restart_service"] [data-outcome]').waitFor()
        // A scan started after: the restart asked first, as a scan would refuse it.
        await act(page, '/datasets/create_project', { name: 'Liver' })
        await act(page, '/scan/scan', {
          project: 'Liver',
          name: 'held',
          pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
        })
        await page.getByRole('button', { name: 'Reboot the PC…' }).click()
        const force = page.getByRole('button', { name: 'Force it' })
        await force.waitFor()
        await closeNotices(page)
        await force.focus()
        await page
          .locator('[data-action="reboot"]')
          .evaluate((one) => one.scrollIntoView({ block: 'center' }))
      },
    },
  },
  'p4.11c2': {
    // The About tab: what Tetera is and runs on, the commit linked and the uptime counting, the
    // guide's link focused; the licences counted below.
    about: {
      route: '#/about',
      then: async (page) => {
        await online(page)
        await page.locator('[data-list="packages"]').waitFor()
        await page.locator('[data-fact="uptime"] dd').filter({ hasText: /\d/ }).waitFor()
        await closeNotices(page)
        await page.locator('[data-guide]').focus()
      },
    },
    // Its licences: the app's packages counted by licence and each listed, opened from the
    // keyboard; the notices open below.
    licences: {
      route: '#/about',
      then: async (page) => {
        await online(page)
        const packages = page.locator('[data-list="packages"]')
        await page.locator('[data-notices] summary').focus()
        await page.keyboard.press('Enter')
        await page.locator('[data-notices] pre').waitFor()
        await closeNotices(page)
        // Opened from the keyboard, its focus shown.
        await packages.locator('summary').focus()
        await page.keyboard.press('Enter')
        await packages.locator('tbody tr').first().waitFor()
        await packages.evaluate((list) => list.scrollIntoView({ block: 'start' }))
      },
    },
  },
  'p4.11c': {
    // The Logging tab: the settings written forty times, a status record's fields asked for, and
    // the list scrolled up, holding, with the three records made since counted; the log's file
    // below.
    logging: {
      route: '#/logging',
      then: async (page) => {
        await online(page)
        const list = page.getByRole('list', { name: 'Records', exact: true })
        for (let i = 0; i < 40; i += 1)
          await act(page, '/settings/set_log_filter', { filter: null })
        await page.waitForFunction(
          () => Number(document.querySelector('.rows')?.getAttribute('data-count')) > 40,
        )
        // Scrolled to the top, again if a record arrived first and the list followed it.
        const held = page.locator('[data-held]')
        while (!(await held.isVisible())) {
          await page.locator('.virtual').evaluate((box) => (box.scrollTop = 0))
          await held.waitFor({ timeout: 1_000 }).catch(() => undefined)
        }
        for (let i = 0; i < 3; i += 1) await act(page, '/settings/set_log_filter', { filter: null })
        await page.getByText(/^\d+ new records$/).waitFor()
        await list.locator('[data-seq]').filter({ hasText: 'the status is' }).first().click()
        await page.locator('[data-chosen]').waitFor()
        await page.locator('[data-file="tetera.log"]').waitFor()
        await closeNotices(page)
        await page.getByRole('button', { name: 'Follow' }).focus()
      },
    },
  },
  'p4.11b3': {
    // The Extensions section: the fixture, loaded by this start, disabled at the next; the
    // workflow fixture's package chosen and installed since, which loads at the next; the restart
    // above saying both.
    extensions: {
      route: '#/settings/extensions',
      then: async (page) => {
        await online(page)
        const section = page.locator('[data-extensions]')
        await section.locator('[data-extension] [data-start="now"]').first().waitFor()
        await section.getByRole('button', { name: 'Disable Artifacts' }).click()
        await section.locator('input[data-choose]').setInputFiles({
          name: 'workflow-0.1.0.tetx',
          mimeType: 'application/octet-stream',
          buffer: Buffer.from(await workflowPackage()),
        })
        await section.locator('[data-group="install"] [role="status"]').waitFor()
        await page.locator('[data-panel="restart"] li').nth(1).waitFor()
        await closeNotices(page)
        await section.getByRole('button', { name: 'Choose a package…' }).focus()
      },
    },
  },
  'p4.11b2': {
    // The Simulator section scrolled to its faults: the stage in alarm as the status says, above
    // the faults to inject, and Clear.
    simulator: {
      route: '#/settings/simulator',
      then: async (page) => {
        await online(page)
        await act(page, '/simulation/inject', { imperfection: 'stage_alarm' })
        await page.locator('[data-said="stage"][data-level="fault"]').waitFor()
        await closeNotices(page)
        const faults = page.locator('[data-group="faults"]')
        await faults.getByRole('button', { name: 'Clear', exact: true }).focus()
        await faults.evaluate((group) => group.scrollIntoView({ block: 'end' }))
      },
    },
  },
  'p4.11b': {
    // Calibration's wizard: the dark and the pixel size done, the place the flat field, its words
    // the app's, and Run; two versions, the newest in use.
    steps: {
      route: '#/settings/calibration',
      then: async (page) => {
        await online(page)
        await calibrated(page, 'dark')
        await calibrated(page, 'pixel_size')
        await page.reload()
        await online(page)
        await page.locator('[data-step="pixel_size"] .state', { hasText: 'Done' }).waitFor()
        await page.locator('[data-shown="flat"]').getByRole('button', { name: 'Run' }).focus()
      },
    },
    // The pixel size chosen: what it found, and the versions, one to choose.
    found: {
      route: '#/settings/calibration',
      then: async (page) => {
        await online(page)
        await calibrated(page, 'dark')
        await calibrated(page, 'pixel_size')
        await page.reload()
        await online(page)
        await page.locator('[data-step="pixel_size"] button').click()
        await page.locator('[data-shown="pixel_size"] [data-found]').waitFor()
        await page.locator('[data-versions] form').waitFor()
      },
    },
  },
  'p4.11a2': {
    // The Display section: the harbor accent chosen, the theme the computer's, Reset offered.
    display: {
      route: '#/settings/display',
      then: async (page) => {
        await online(page)
        await page.getByLabel('Accent').selectOption('harbor')
        await page
          .locator('[data-section="display"]')
          .getByRole('button', { name: 'Reset' })
          .focus()
      },
    },
    // The Camera section: a balance of the reader's own, and the live view's defaults lowered,
    // a quality out of range refused at its field.
    camera: {
      route: '#/settings/camera',
      then: async (page) => {
        await online(page)
        await put(page, '/camera/white_balance', { red: 1.2, green: 1, blue: 1.9 })
        await put(page, '/preview/defaults', {
          width: 1920,
          height: 1280,
          roi: null,
          quality: 70,
          max_rate: 30,
          white_balance: [1, 1, 1],
        })
        await holding(page, 'white_balance.blue', '1.9')
        await holding(page, 'max_rate', '30')
        const quality = page.locator('[data-field="quality"] input')
        await quality.fill('120')
        await quality.press('Enter')
        await page.locator('[data-field="quality"] .refusal', { hasText: '100' }).waitFor()
      },
    },
    // The Stage section: a speed of the reader's own.
    stage: {
      route: '#/settings/stage',
      then: async (page) => {
        await online(page)
        await put(page, '/stage/speed', 12_000)
        await holding(page, 'speed', '12000')
        await page.locator('[data-section="stage"]').getByRole('button', { name: 'Reset' }).focus()
      },
    },
  },
  'p4.11a': {
    // The System section: the data folder kept for the next start, the restart it needs said
    // with its reason; the log filter in force, the scratch folder the configuration's.
    system: { route: '#/settings/system', then: (page) => settingsKept(page, false) },
    // The restart asked of Power: what it would run, a dry run.
    restart: { route: '#/settings/system', then: (page) => settingsKept(page, true) },
  },
  'p4.10d5': {
    // Recognition's summary to be made: the capture and its result offered, the result chosen.
    make: { route: '#/reports', then: (page) => making(page, false) },
    // Two reports made in the pane: Recognition's summary of the result, linked, and A dataset's
    // summary of the capture.
    made: { route: '#/reports', then: (page) => making(page, true) },
    // The result's report at its own address: its page in the frame, Print and its HTML.
    report: {
      route: '#/reports',
      then: async (page) => {
        await making(page, true)
        await page
          .locator('[data-made]')
          .filter({ hasText: "Recognition's summary" })
          .getByRole('link', { name: 'See the report' })
          .click()
        await page.frameLocator('iframe[data-report]').locator('figure img').first().waitFor()
        await page.getByRole('button', { name: 'Print', exact: true }).focus()
      },
    },
  },
  'p4.10d4': {
    // Recognition's summary saved as the user's own, a frame's region added through a look, its
    // further settings open, and a chart lacking its column.
    templates: {
      route: "#/reports/Recognition's summary",
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 2500 })
        const recognition = await outputOf(page, '/reports/get_template', {
          name: "Recognition's summary",
        })
        await act(page, '/reports/save_template', {
          template: { ...(recognition as object), name: 'Nuclei, closer' },
        })
        await page.goto(new URL('#/reports/Nuclei, closer', page.url()).href)
        await page.locator('#template-heading').filter({ hasText: 'Nuclei, closer' }).waitFor()
        await page.locator('a[data-template="Nuclei, closer"]').waitFor()
        for (const at of [0, 0, 0, 0])
          await page.locator(`[data-block="${at}"] [data-move="remove"]`).click()
        await page.getByRole('combobox', { name: 'Kind', exact: true }).click()
        await page.getByRole('option', { name: 'Frame', exact: true }).click()
        await page.getByRole('button', { name: 'Add a block', exact: true }).click()
        const frame = page.locator('[data-block="1"]')
        await frame.getByText('More settings').click()
        await frame.getByRole('button', { name: 'Set', exact: true }).click()
        for (const [field, value] of [
          ['region.x', '2000'],
          ['region.y', '1200'],
          ['region.width', '800'],
          ['region.height', '600'],
          ['look.white', '4095'],
        ] as const) {
          await frame.locator(`[data-field="${field}"] input`).fill(value)
          await frame.locator(`[data-field="${field}"] input`).press('Tab')
        }
        await page.getByRole('combobox', { name: 'Kind', exact: true }).click()
        await page.getByRole('option', { name: 'Chart', exact: true }).click()
        await page.getByRole('button', { name: 'Add a block', exact: true }).click()
        await page.locator('[data-block="2"] [data-field="artifact"] input').fill('nuclei')
        await page.locator('[data-block="2"] [data-field="artifact"] input').press('Tab')
        await page.locator('#template-heading').focus()
      },
    },
  },
  'p4.10c4': {
    // The z-stack's depth map, its profile along a line drawn across the tissue by the pointer,
    // a sample chosen along it by the chart's arrows, and marked on the map.
    profile: {
      route: '#/gallery',
      then: async (page) => {
        const stack = await zStack(page)
        await act(page, '/workflows/run', {
          workflow: 'depth.map',
          parameters: { dataset: stack, recipe: 'colour' },
        })
        await idle(page)
        await openedInThreeD(page, 0)
        await page.locator('.map canvas[data-drawn]').waitFor()
        const map = page.locator('.map canvas')
        const [w, h] = await map.evaluate((c: HTMLCanvasElement) => [c.width, c.height])
        const box = (await page.locator('.drawn').boundingBox())!
        const scale = Math.min(box.width / w!, box.height / h!)
        const at = (u: number, v: number) =>
          [box.x + u * w! * scale, box.y + v * h! * scale] as const
        await page.mouse.move(...at(0.06, 0.12))
        await page.mouse.down()
        await page.mouse.move(...at(0.5, 0.42), { steps: 8 })
        await page.mouse.up()
        const slider = page.getByRole('slider', { name: 'Along the profile' })
        await slider.focus()
        await page.keyboard.press('Home')
        for (let i = 0; i < 12; i++) await page.keyboard.press('Shift+ArrowRight')
        await page.locator('[data-line] .marked').first().waitFor({ state: 'attached' })
        await page.locator('.status-indicator').waitFor()
        await closeNotices(page)
        await page.locator('h1').focus()
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.10c3': {
    // The z-stack's depth map, made by `depth.map` on the CPU, as a surface, as it is first shown;
    // its image below it.
    surface: {
      route: '#/gallery',
      then: async (page) => {
        const stack = await zStack(page)
        await act(page, '/workflows/run', {
          workflow: 'depth.map',
          parameters: { dataset: stack, recipe: 'colour' },
        })
        await idle(page)
        await openedInThreeD(page, 0)
        await page.locator('.map canvas[data-drawn]').waitFor()
        await page.locator('.status-indicator').waitFor()
        await closeNotices(page)
        await page.locator('h1').focus()
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.10c2': {
    // A stack in colour, as its slices: crossing where a cell was clicked in the view from above,
    // the side views stretched to a quarter of its shorter side.
    slices: {
      route: '#/gallery',
      then: async (page) => {
        await inThreeD(page, 'colour')
        await page.getByRole('button', { name: 'Slices' }).click()
        await sliced(page)
        const above = page.locator('.slice[data-axis="z"] canvas')
        const { width, height } = (await above.boundingBox())!
        const planes = await page.locator('.slice[data-axis="x"]').getAttribute('data-plane')
        await above.click({ position: { x: 0.3 * width, y: 0.45 * height } })
        await page.locator(`.slice[data-axis="x"]:not([data-plane="${planes}"])`).waitFor()
        await sliced(page)
        await closeNotices(page)
        await page.locator('h1').focus()
        await page.mouse.move(0, 0)
      },
    },
    // The same stack as absorbance in Hot, clipped by its box: x to 60 % and z from 30 %.
    box: {
      route: '#/gallery',
      then: async (page) => {
        await inThreeD(page, 'absorbance')
        await page.getByRole('combobox', { name: 'Colours' }).click()
        await page.getByRole('option', { name: 'Hot' }).click()
        for (const [name, key, times] of [
          ['x to', 'ArrowLeft', 40],
          ['z from', 'ArrowRight', 30],
        ] as const) {
          await page.getByRole('slider', { name }).focus()
          for (let k = 0; k < times; k++) await page.keyboard.press(key)
        }
        // No focus left to ring, as the keys were used; and any notice come since, closed.
        await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
        await closeNotices(page)
      },
    },
  },
  'p4.10c': {
    // A volume of a stack in colour, in 3D: its own colours, the ramp over each voxel's darkness.
    colour: { route: '#/gallery', then: (page) => inThreeD(page, 'colour') },
    // The same stack as absorbance, through the Hot preset.
    density: {
      route: '#/gallery',
      then: async (page) => {
        await inThreeD(page, 'absorbance')
        await page.getByRole('combobox', { name: 'Colours' }).click()
        await page.getByRole('option', { name: 'Hot' }).click()
        await page.locator('h1').focus()
      },
    },
  },
  'p4.10b2': {
    // The run's table under the picture, sorted by area, largest first; the first row of its
    // second page, from the frame's middle, shown: the view centred on its outline, and near
    // enough to see.
    row: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await found(page, 2_000, { tabled: true })
        await viewing(page, 'cortex')
        await page.locator('[data-layer="outlines"]').getByRole('checkbox').click()
        const under = page.getByRole('group', { name: 'Under the picture' })
        await under.getByRole('button', { name: 'nuclei' }).click()
        const area = page.getByRole('button', { name: 'area (px²)' })
        await area.click()
        await area.click()
        await page.locator('thead th[aria-sort="descending"]').waitFor()
        await page.getByRole('button', { name: 'The rows after' }).click()
        await page.locator('tbody tr[data-key="1008"]').waitFor()
        await page.locator('tbody th button').first().click()
        await page.locator('canvas.outlines[data-chosen]').waitFor()
        await shown(page)
        await page.locator('.status-indicator[data-level="ok"]').waitFor({ timeout: 60_000 })
        await closeNotices(page)
        await page.mouse.move(0, 0)
      },
    },
    // The run's summary under the picture: its report, made into a page since P4.10d.
    summary: { route: '#/gallery', then: (page) => summaryShown(page, false) },
  },
  'p4.10d': {
    // The run's summary under the picture, its Markdown made into a page by the server.
    summary: { route: '#/gallery', then: (page) => summaryShown(page, true) },
  },
  'p4.10b': {
    // A frame's 2,000 outlines found, drawn across it, and their counts in the view and the frame.
    whole: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await found(page, 2_000)
        await viewing(page, 'cortex')
        await page.locator('[data-layer="outlines"]').getByRole('checkbox').click()
        await page.locator('canvas.outlines[data-drawn="2000"]').waitFor()
        await page.locator('.status-indicator[data-level="ok"]').waitFor({ timeout: 60_000 })
        await closeNotices(page)
        await page.mouse.move(0, 0)
      },
    },
    // Nearer, the outlines labelled, and one chosen by a click.
    chosen: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await viewing(page, 'cortex')
        await page.locator('[data-layer="outlines"]').getByRole('checkbox').click()
        const deep = page.locator('.deep')
        await deep.focus()
        for (let i = 0; i < 6; i++) await page.keyboard.press('+')
        await shown(page)
        const box = (await deep.boundingBox())!
        await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
        await page.locator('canvas.outlines[data-chosen]').waitFor()
        // The capture's dropped frames, on a busy machine, past: they aren't this picture's.
        await page.locator('.status-indicator[data-level="ok"]').waitFor({ timeout: 60_000 })
        await closeNotices(page)
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.10a3': {
    // A frame's shapes kept and measured: a box labelled and a point, saved, and their table under
    // the picture, each channel's mean and deviation.
    table: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await act(page, '/datasets/create_project', { name: 'Kidney' })
        await act(page, '/camera/start_streaming', {})
        await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
        await act(page, '/capture/capture', {
          project: 'Kidney',
          name: 'cortex',
          kind: { kind: 'single' },
        })
        await idle(page)
        // Stopped, so that no notice of its dropped frames comes over the picture.
        await act(page, '/camera/stop_streaming', {})
        await viewing(page, 'cortex')
        await closeNotices(page)
        const deep = page.locator('.deep')
        const box = (await deep.boundingBox())!
        const at = (x: number, y: number) => [box.x + x, box.y + y] as const
        const panel = page.getByRole('region', { name: 'Shapes', exact: true })
        const tool = (name: string) => panel.getByRole('button', { name, exact: true })
        await tool('Box').click()
        await page.mouse.move(...at(330, 300))
        await page.mouse.down()
        await page.mouse.move(...at(420, 370), { steps: 4 })
        await page.mouse.up()
        const label = page.getByRole('textbox', { name: 'Label' })
        await label.fill('a nucleus')
        await label.press('Tab')
        await tool('Point').click()
        await page.mouse.click(...at(200, 200))
        await tool('Choose').click()
        await page
          .getByRole('region', { name: 'The shapes’ measurements' })
          .locator('tbody tr')
          .nth(1)
          .waitFor()
        await panel.locator('[data-kept="saved"]').waitFor()
        await page.mouse.move(...at(800, 600))
        await closeNotices(page)
      },
    },
  },
  'p4.10a2': {
    // A frame's shapes: a box chosen and labelled, its handles at its corners; a point, a line and
    // a polygon; each listed with its measures in µm.
    shapes: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await act(page, '/datasets/create_project', { name: 'Kidney' })
        await act(page, '/camera/start_streaming', {})
        await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
        await act(page, '/capture/capture', {
          project: 'Kidney',
          name: 'cortex',
          kind: { kind: 'single' },
        })
        await idle(page)
        // Stopped, so that no notice of its dropped frames comes over the picture.
        await act(page, '/camera/stop_streaming', {})
        await viewing(page, 'cortex')
        await closeNotices(page)
        const deep = page.locator('.deep')
        const box = (await deep.boundingBox())!
        const at = (x: number, y: number) => [box.x + x, box.y + y] as const
        const tool = (name: string) =>
          page
            .getByRole('region', { name: 'Shapes', exact: true })
            .getByRole('button', { name, exact: true })
        await tool('Box').click()
        await page.mouse.move(...at(330, 300))
        await page.mouse.down()
        await page.mouse.move(...at(420, 370), { steps: 4 })
        await page.mouse.up()
        await page.getByRole('textbox', { name: 'Label' }).fill('a nucleus')
        await tool('Point').click()
        await page.mouse.click(...at(200, 200))
        await tool('Line').click()
        await page.mouse.click(...at(150, 500))
        await page.mouse.click(...at(450, 540))
        await tool('Polygon').click()
        for (const [x, y] of [
          [560, 250],
          [700, 230],
          [740, 360],
          [600, 400],
        ] as const)
          await page.mouse.click(...at(x, y))
        await page.mouse.click(...at(560, 250))
        await tool('Choose').click()
        await page.locator('li[data-shape="0"] button').click()
        await page.mouse.move(...at(800, 600))
        await closeNotices(page)
      },
    },
    // A polygon begun by the keys: the crosshair at the middle, the points so far dashed to it.
    keys: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.emulateMedia({ reducedMotion: 'reduce' })
        // A project of its own: the theme's server has the shapes' already.
        await act(page, '/datasets/create_project', { name: 'Medulla' })
        await act(page, '/camera/start_streaming', {})
        await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
        await act(page, '/capture/capture', {
          project: 'Medulla',
          name: 'medulla',
          kind: { kind: 'single' },
        })
        await idle(page)
        // Stopped, so that no notice of its dropped frames comes over the picture.
        await act(page, '/camera/stop_streaming', {})
        await page.locator('[data-project]', { hasText: 'Medulla' }).click()
        await viewing(page, 'medulla')
        await closeNotices(page)
        await page
          .getByRole('region', { name: 'Shapes', exact: true })
          .getByRole('button', { name: 'Polygon', exact: true })
          .click()
        const deep = page.locator('.deep')
        await deep.focus()
        await page.keyboard.press('+')
        await shown(page)
        const drawn = () =>
          page.evaluate(
            () => new Promise((go) => requestAnimationFrame(() => requestAnimationFrame(go))),
          )
        for (const key of ['ArrowRight', 'ArrowDown']) {
          await page.keyboard.press('Space')
          await page.keyboard.press(key)
          await drawn()
        }
        await closeNotices(page)
        await deep.focus()
        await page.keyboard.press('ArrowLeft')
        await drawn()
      },
    },
  },
  'p4.09b2': {
    // The newer run's values, sorted by red's mean, highest first.
    values: {
      route: '#/workspace',
      then: async (page) => {
        await measuredTwice(page)
        const newer = page.locator('[data-key]').first()
        await newer.locator('[data-values-of] summary').click()
        const mean = newer.locator('[data-column="table.mean.0"] button')
        await mean.click()
        await mean.click()
        await closeNotices(page)
      },
    },
    // The two compared, at frame 2; and Run again's note of what has changed since the older ran.
    compared: {
      route: '#/workspace',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1300 })
        await measuredTwice(page)
        const frame = page.locator('[data-compared]').getByRole('spinbutton')
        await frame.fill('2')
        await frame.press('Enter')
        await page.locator('[data-compared]').scrollIntoViewIfNeeded()
        await closeNotices(page)
      },
    },
  },
  'p4.09b': {
    // Run on…: two captures chosen.
    dialog: {
      route: '#/workspace',
      then: async (page) => {
        await runnable(page)
        await page.getByRole('button', { name: 'Run on…', exact: true }).click()
        for (const name of ['Slide 4', 'Slide 5'])
          await page.locator(`[data-dataset="${name}"] [role="checkbox"]`).click()
      },
    },
    // The runs, each done, under the library.
    runs: { route: '#/workspace', then: ranOnBoth },
    // Slide 4's results, after the runs: where its run came from, and run again, reused.
    results: {
      route: '#/workspace',
      then: async (page) => {
        const slide = (await liver(page)).find(({ name }) => name === 'Slide 4')!
        await page.goto(new URL(`#/results/${slide.id}`, page.url()).href)
        await page.locator('[data-key] summary', { hasText: 'Where it came from' }).click()
        await page.getByRole('button', { name: 'Run again' }).click()
        await page.locator('[data-reused]').waitFor()
        await closeNotices(page)
      },
    },
  },
  'p4.09a4': {
    // Crop and measure with a zero width: the server's problem at its field, and why it can't be
    // saved.
    problem: {
      route: '#/workspace/crop and measure',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1100 })
        await page.locator('[data-parameters="crop"] summary').click()
        const width = page.locator('[data-parameters="crop"] [data-field="width"] input')
        await width.fill('0')
        await width.press('Enter')
        await page.locator('[data-parameters="crop"] [data-field="width"] .error').waitFor()
        await width.blur()
      },
    },
    // Denoise saved as another name.
    saveAs: {
      route: '#/workspace/denoise',
      then: async (page) => {
        await page.locator('#recipe-unsavable').filter({ hasText: "Tetera's own" }).waitFor()
        await page.getByRole('button', { name: 'Save as…' }).click()
        await page.getByRole('dialog').getByRole('textbox').fill('denoise, gently')
      },
    },
    // A recipe of the user's changed, and another opened: asked first.
    leave: {
      route: '#/workspace',
      then: async (page) => {
        const denoise = await outputOf(page, '/pipeline/get_recipe', { name: 'denoise' })
        await act(page, '/pipeline/save_recipe', {
          recipe: { ...(denoise as object), name: 'denoise, gently' },
        })
        await page.locator('a[data-recipe="denoise, gently"]').click()
        await page.locator('#recipe-heading').filter({ hasText: 'denoise, gently' }).waitFor()
        await page.locator('.about input').nth(1).fill('Gentler than the stock one.')
        await page.locator('.about input').nth(1).press('Tab')
        await page.locator('a[data-recipe="raw-to-colour"]').click()
        await page.getByRole('alertdialog').waitFor()
      },
    },
  },
  'p4.09a3': {
    // Crop and measure, a second crop added whose rectangle is half given, what it lacks said.
    parameters: {
      route: '#/workspace/crop and measure',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1400 })
        await page.getByRole('button', { name: 'Add a step' }).click()
        await page.getByLabel('Search the nodes').fill('crop')
        await page.locator('[data-node="tetera.crop"]').click()
        const added = page.locator('[data-parameters="crop_2"]')
        await added.locator('summary').click()
        for (const [field, value] of [
          ['x', '16'],
          ['y', '16'],
        ] as const) {
          await added.locator(`[data-field="${field}"] input`).fill(value)
          await added.locator(`[data-field="${field}"] input`).press('Enter')
        }
        await added.locator('.lacking').waitFor()
      },
    },
    // Raw to colour, what may feed the demosaicking listed: the raw frames above it.
    choice: {
      route: '#/workspace/raw-to-colour',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1000 })
        await page.getByRole('combobox', { name: 'raw of rgb' }).click()
        await page.getByRole('option').first().waitFor()
      },
    },
    // Crop and measure with an output added, and the recipe as JSON open.
    json: {
      route: '#/workspace/crop and measure',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1700 })
        await page.getByRole('button', { name: 'Add an output' }).click()
        await page.locator('.recipe-json summary').click()
        await page.locator('.recipe-json pre').waitFor()
      },
    },
  },
  'p4.09a2': {
    // The recipes' library, one of the user's among Tetera's own.
    library: {
      route: '#/workspace',
      then: async (page) => {
        const denoise = await outputOf(page, '/pipeline/get_recipe', { name: 'denoise' })
        await act(page, '/pipeline/save_recipe', {
          recipe: { ...(denoise as object), name: 'denoise, gently' },
        })
        await page.locator('a[data-recipe="denoise, gently"]').waitFor()
      },
    },
    // Crop and measure open, a bilateral step moved above the crop, unfed and marked.
    editor: {
      route: '#/workspace/crop and measure',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1100 })
        await page.getByRole('button', { name: 'Add a step' }).click()
        await page.getByLabel('Search the nodes').fill('bilateral')
        await page.locator('[data-node="tetera.bilateral"]').click()
        await page.keyboard.press('Alt+ArrowUp')
        await page.keyboard.press('Alt+ArrowUp')
        await page
          .locator('[data-step]')
          .first()
          .and(page.locator('[data-step="bilateral"]'))
          .waitFor()
      },
    },
    // The palette of nodes, searched.
    palette: {
      route: '#/workspace/denoise',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1500 })
        await page.getByRole('button', { name: 'Add a step' }).click()
        await page.getByLabel('Search the nodes').fill('colour')
        await page.locator('[data-node]').first().waitFor()
      },
    },
  },
  'p4.08c2': {
    // A project's imports, ended: two pictures imported, and a text that isn't one.
    imports: {
      route: '#/gallery',
      then: async (page) => {
        await brought(page)
        await closeNotices(page)
      },
    },
    // Files held over a project's datasets, about to be dropped.
    dropping: {
      route: '#/gallery',
      then: async (page) => {
        await act(page, '/datasets/create_project', { name: 'Liver' })
        await page.getByRole('heading', { name: 'Liver' }).waitFor()
        const held = await page.evaluateHandle(() => {
          const transfer = new DataTransfer()
          transfer.items.add(new File([new Uint8Array(8)], 'cells.png', { type: 'image/png' }))
          return transfer
        })
        await page.dispatchEvent('.datasets', 'dragenter', { dataTransfer: held })
        await page.locator('.datasets[data-over]').waitFor()
      },
    },
    // A dataset's second frame exported as PNG, to download, and listed among its files.
    export: {
      route: '#/gallery',
      then: async (page) => {
        await brought(page)
        await page.locator('a[data-dataset]', { hasText: 'A burst over the vessel' }).click()
        const part = page.locator('[data-export]')
        await part.locator('[data-field="format"] button').click()
        await page.getByRole('option', { name: 'PNG, a frame' }).click()
        const frame = part.locator('[data-field="frame"] input')
        await frame.fill('2')
        await frame.press('Enter')
        await part.locator('[data-download]').waitFor()
        await pictured(page)
        await closeNotices(page)
      },
    },
  },
  'p4.08b3': {
    // A frame with its result and its labels over it, the labels at a third, brought near enough
    // to see each label's pixel.
    layers: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await labelled(page)
        await viewing(page, 'Nuclei')
        const layers = page.locator('[data-layer]')
        await layers.nth(1).waitFor()
        for (const n of [0, 1]) await layers.nth(n).getByRole('checkbox').click()
        const strength = layers.nth(1).locator('input[type="range"]')
        await strength.fill('0.35')
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await page.locator('.deep').focus()
        for (let i = 0; i < 9; i++) await page.keyboard.press('+')
        await shown(page)
        await closeNotices(page)
        const box = (await page.locator('.deep').boundingBox())!
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 3)
      },
    },
    // The labels by themselves, from their result's page, brought near.
    labels: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('a[data-dataset]', { hasText: 'Nuclei' }).click()
        await page.locator('[data-results] a').click()
        await page.getByRole('link', { name: 'View it' }).click()
        await shown(page)
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await page.locator('.deep').focus()
        for (let i = 0; i < 9; i++) await page.keyboard.press('+')
        await shown(page)
        await closeNotices(page)
        const box = (await page.locator('.deep').boundingBox())!
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 3)
      },
    },
  },
  'p4.08b2': {
    // A burst's fifth frame, nearer, the cursor in µm and the scale bar.
    burst: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.emulateMedia({ reducedMotion: 'reduce' })
        await act(page, '/datasets/create_project', { name: 'Liver' })
        await act(page, '/camera/start_streaming', {})
        await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
        const kind = { kind: 'burst', count: 6 }
        await act(page, '/capture/capture', { project: 'Liver', name: 'A burst', kind })
        await idle(page)
        await viewing(page, 'A burst')
        const deep = page.locator('.deep')
        await deep.focus()
        for (let i = 0; i < 4; i++) {
          await page.keyboard.press('PageDown')
          await shown(page)
        }
        for (let i = 0; i < 2; i++) await page.keyboard.press('+')
        await shown(page)
        // The notices closed first: their buttons are pressed by the pointer.
        await closeNotices(page)
        const box = (await deep.boundingBox())!
        await page.mouse.move(box.x + box.width / 2 + 40, box.y + box.height / 2 + 20)
      },
    },
    // A stack's plane nearest the focus, and its z.
    stack: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await act(page, '/datasets/create_project', { name: 'Tonsil 3' })
        await act(page, '/camera/start_streaming', {})
        await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
        const pattern = { kind: 'z_range', from: 990, to: 1010, step: 5 }
        await act(page, '/scan/scan', { project: 'Tonsil 3', name: 'A stack', pattern })
        await idle(page)
        await page.locator('[data-project]', { hasText: 'Tonsil 3' }).click()
        await viewing(page, 'A stack')
        await page.getByRole('slider', { name: 'Frame' }).focus()
        await page.keyboard.press('ArrowRight')
        await page.keyboard.press('ArrowRight')
        await page.locator('[data-fact="z"]', { hasText: '1000.00' }).waitFor()
        await shown(page)
        await closeNotices(page)
        const box = (await page.locator('.deep').boundingBox())!
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
      },
    },
  },
  'p4.08a3': {
    // A burst of twenty: what it holds, its result, its files and its frames.
    dataset: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1100 })
        await filled(page)
        await developed(page)
        await page.locator('a[data-dataset]', { hasText: 'A burst' }).click()
        await page.locator('[data-results] a').waitFor()
        await page.locator('.frames tbody tr').last().waitFor()
        await pictured(page)
        await closeNotices(page)
        await page.locator('h1').focus()
      },
    },
    // Its result: the recipe as it ran, and the way to its source.
    result: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 1100 })
        await page.locator('a[data-dataset]', { hasText: 'A burst' }).click()
        await page.locator('[data-results] a').click()
        await page.locator('[data-origin]').waitFor()
        await page.locator('.frames tbody tr').last().waitFor()
        await pictured(page)
        await online(page)
      },
    },
    // A project about to be deleted, what goes with it named.
    deleting: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('a[data-dataset] img').first().waitFor()
        await page.getByRole('button', { name: 'Delete…' }).click()
        await page.getByRole('alertdialog').waitFor()
        await online(page)
      },
    },
  },
  'p4.08a2': {
    // No project yet.
    empty: {
      route: '#/gallery',
      then: async (page) => {
        await page.locator('.projects .none').waitFor()
        await online(page)
      },
    },
    // A project's cards, the keyboard on one.
    cards: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await filled(page)
        await page.waitForFunction(() => {
          const all = [...document.querySelectorAll<HTMLImageElement>('a[data-dataset] img')]
          return all.length === 5 && all.every((image) => image.naturalWidth > 0)
        })
        await closeNotices(page)
        await tabTo(page, '[data-field="sort"] [role="combobox"]')
        await page.keyboard.press('ArrowRight')
      },
    },
    // Searched, by a dataset's kind and its name.
    searched: {
      route: '#/gallery',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('a[data-dataset] img').first().waitFor()
        await page.locator('[data-field="search"] input').fill('capture slide')
        await page.getByText('4 of 5 datasets').waitFor()
        await online(page)
      },
    },
  },
  'p4.01b': { welcome: '#/' },
  'p4.02a': { welcome: '#/' },
  'p4.02a2': { gallery: '#/dev/gallery' },
  'p4.02b': { controls: '#/dev/gallery/controls' },
  'p4.02b2': { controls: '#/dev/gallery/controls' },
  'p4.02c': {
    choosers: '#/dev/gallery/choosers',
    list: {
      route: '#/dev/gallery/choosers',
      then: async (page) => {
        await page.locator('[data-control="select-enabled"] [role="combobox"]').focus()
        await page.keyboard.press('Enter')
        await page.getByRole('option', { name: '20×' }).hover()
      },
    },
    tooltip: {
      route: '#/dev/gallery/choosers',
      then: async (page) => {
        await tabTo(page, '[data-control="tooltip-button"]')
        await page.locator('.ui-tooltip').waitFor()
      },
    },
  },
  'p4.02c2': {
    notices: {
      route: '#/dev/gallery/overlays',
      then: async (page) => {
        for (const level of ['success', 'warning', 'failure']) {
          await page.locator(`[data-control="raise-${level}"]`).click()
        }
        await page.mouse.move(0, 0)
      },
    },
    dialog: {
      route: '#/dev/gallery/overlays',
      then: async (page) => {
        await page.locator('[data-control="raise-info"]').click()
        await page.mouse.move(0, 0)
        // From the keyboard, so the field's focus ring shows as a reader's would.
        await tabTo(page, 'a[href="#/dev/gallery"]')
        await page.keyboard.press('Enter')
        await page.locator('.ui-dialog').waitFor()
      },
    },
    alert: {
      route: '#/dev/gallery/overlays',
      then: async (page) => {
        await page.locator('[data-control="delete"]').focus()
        await page.keyboard.press('Enter')
        await page.locator('.ui-dialog').waitFor()
      },
    },
  },
  'p4.03a2': {
    things: '#/dev/things',
    camera: {
      route: '#/dev/things/camera',
      then: async (page) => {
        // An action run to its end, and a value the camera refuses, in its words.
        await page.locator('[data-action="stop_streaming"] button[type="submit"]').click()
        await page.locator('[data-action="stop_streaming"] [data-status="completed"]').waitFor()
        await page.locator('[data-property="exposure"] input').fill('50000')
        await page.locator('[data-property="exposure"] input').press('Enter')
        await page.locator('[data-property="exposure"] .error').waitFor()
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.03b': {
    online: {
      route: '#/dev/things/stage',
      then: async (page) => {
        await page.locator('.connection[data-state="online"]').waitFor()
      },
    },
    // Its route stays for the next picture, which Lost outranks.
    mismatch: {
      route: '#/dev/things/stage',
      then: async (page) => {
        await page.route('**/openapi.json', async (route) => {
          const answer = await route.fetch()
          const document = (await answer.json()) as { info: { version: string } }
          document.info.version = '0.0.1'
          await route.fulfill({ response: answer, json: document })
        })
        await page.reload()
        await page.locator('.connection[data-state="mismatch"]').waitFor()
      },
    },
    lost: {
      route: '#/dev/things/stage',
      then: async (page) => {
        // The status Thing's socket closed as soon as it opens: the server is never heard.
        await page.routeWebSocket(/\/status\/ws$/, (socket) => socket.close())
        await page.reload()
        await page.locator('.connection[data-state="lost"]').waitFor()
      },
    },
  },
  'p4.03b2': {
    live: {
      route: '#/dev/things/camera',
      then: async (page) => {
        await page.locator('[data-property="exposure"] output', { hasText: /^\d/ }).waitFor()
      },
    },
    refused: {
      route: '#/dev/things/camera',
      then: async (page) => {
        const exposure = page.locator('[data-property="exposure"]')
        await exposure.locator('output', { hasText: /^\d/ }).waitFor()
        await exposure.locator('input').fill('50000')
        await exposure.getByRole('button', { name: 'Write' }).click()
        await exposure.locator('.error').waitFor()
      },
    },
    // The camera's reads refused from here: what they keep is stale 5 s later, what its socket
    // tells isn't.
    stale: {
      route: '#/dev/things/camera',
      then: async (page) => {
        await page.locator('[data-property="exposure"] output', { hasText: /^\d/ }).waitFor()
        await page.route(/\/camera\/[a-z_]+$/, (route) =>
          route.fulfill({ status: 503, json: { detail: 'the camera is away' } }),
        )
        await page.locator('[data-property="exposure"] span.stale').waitFor({ timeout: 10_000 })
      },
    },
  },
  'p4.04a': {
    control: { route: '#/control', then: online },
    settings: { route: '#/settings', then: online },
    // The rail from the keyboard: its stop on Control, moved to Scan.
    rail: {
      route: '#/control',
      then: async (page) => {
        await online(page)
        await page.keyboard.press('Tab')
        await page.keyboard.press('Tab')
        await page.keyboard.press('ArrowDown')
      },
    },
    away: {
      route: '#/control',
      then: async (page) => {
        // The status Thing's socket closed as soon as it opens: the server is never heard.
        await page.routeWebSocket(/\/status\/ws$/, (socket) => socket.close())
        await page.reload()
        // Lost once the server has been silent for 3 s, after the page's 2 s of Waiting.
        await page.locator('.connection-word[data-state="lost"]').waitFor()
        await page.locator('.server-away').waitFor()
      },
    },
  },
  'p4.04b': {
    // The stage in alarm: the indicator at Fault, its notice unread, the focus on it.
    indicator: {
      route: '#/dev/gallery',
      then: async (page) => {
        await atFault(page)
        await page.locator('.status-indicator').focus()
      },
    },
    // Its panel opened: the subsystems, and the notices read.
    panel: {
      route: '#/dev/gallery',
      then: async (page) => {
        await atFault(page)
        await page.locator('.status-indicator').click()
        await page.locator('#status-panel [data-subsystem="stage"][data-level="fault"]').waitFor()
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.05a2': {
    // The live view drawn with WebGL2, the camera started with its Start, and Stop offered; and
    // the camera stopped, with Start. The notice of the debug server's camera dropping frames
    // closed.
    live: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.getByRole('button', { name: 'Start' }).click()
        await page.getByRole('button', { name: 'Stop' }).waitFor()
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        await closeNotices(page)
        await page.mouse.move(0, 0)
      },
    },
    stopped: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        // The camera as the picture before left it, streaming: stopped with its Stop.
        const button = page.locator('.live .bar button:enabled')
        await button.waitFor()
        if ((await button.textContent())?.includes('Stop')) await button.click()
        await page.locator('.live [role="status"]').waitFor()
        // Its numbers once no frame has come for 2 s: none drawn in the last second.
        await page.locator('.live[data-stale="true"]').waitFor()
        await closeNotices(page)
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.05b': {
    // The live view zoomed in: four steps by the keys, then three notches of the wheel over a
    // nucleus, about 9.5 device pixels a frame pixel, its pixels squares; the zoom said, the frame
    // the size of the region asked for; and the view focused from the keyboard, its ring inside
    // the canvas. The notice of the debug server's camera dropping frames closed.
    zoomed: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const button = page.locator('.live .bar button:enabled')
        await button.waitFor()
        if ((await button.textContent())?.includes('Start')) await button.click()
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        const canvas = page.locator('.live canvas')
        await canvas.focus()
        for (let i = 0; i < 4; i += 1) await page.keyboard.press('+')
        // A nucleus, at four steps, in the simulator's slide.
        const box = (await canvas.boundingBox())!
        await page.mouse.move(box.x + 202, box.y + 238)
        await page.mouse.wheel(0, -300)
        // A frame of the region asked for, drawn.
        await page.waitForFunction(
          () => {
            const view = document.querySelector<HTMLElement>('.live')
            const region = view?.dataset.region
            if (region === undefined || region === 'whole') return false
            const { width, height } = JSON.parse(region) as { width: number; height: number }
            return view!.querySelector('.numbers')!.textContent!.includes(`${width} × ${height},`)
          },
          null,
          { timeout: 30_000 },
        )
        await page.mouse.move(0, 0)
        await closeNotices(page)
        // Focused from the keyboard, as a key that does nothing there says.
        await canvas.focus()
        await page.keyboard.press('Shift')
      },
    },
  },
  'p4.06b': {
    // The stage panel below the camera's, scrolled into view, the live view streaming beside it:
    // the stage moved to 4,500, 3,000 by *Move to* and come to rest, its position shown to the
    // stage's resolution; Halt pinned at the pane's foot; the target's x focused from the
    // keyboard. The notice of the debug server's camera dropping frames closed.
    stage: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const button = page.locator('.live .bar button:enabled').first()
        await button.waitFor()
        if ((await button.textContent())?.includes('Start')) await button.click()
        const panel = page.locator('[data-panel="stage"]')
        for (const [axis, value] of [
          ['x', '4500'],
          ['y', '3000'],
        ]) {
          const input = panel.locator(`[data-field="target.${axis}"] input`)
          await input.fill(value!)
          await input.press('Enter')
        }
        await panel.getByRole('button', { name: 'Move', exact: true }).click()
        await panel.locator('[data-state] dd', { hasText: 'Moving' }).waitFor()
        await panel.locator('[data-state] dd', { hasText: 'Still' }).waitFor({ timeout: 30_000 })
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        await page.mouse.move(0, 0)
        await closeNotices(page)
        await panel.locator('[data-field="target.x"] input').focus()
        await panel.locator('[data-field="speed"]').scrollIntoViewIfNeeded()
        await page.keyboard.press('Shift')
      },
    },
    // The stage in alarm, in its own words, injected by the simulator; Home focused from the
    // keyboard, the target held back until it is homed.
    alarm: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const panel = page.locator('[data-panel="stage"]')
        await panel.locator('[data-move-to]').waitFor()
        await act(page, '/simulation/inject', { imperfection: 'stage_alarm' })
        await panel.locator('[data-alarm]').waitFor({ timeout: 10_000 })
        await page.mouse.move(0, 0)
        await closeNotices(page)
        await panel.getByRole('button', { name: 'Home' }).focus()
        await panel.locator('[data-field="speed"]').scrollIntoViewIfNeeded()
        await page.keyboard.press('Shift')
      },
    },
  },
  'p4.07c': {
    // A raster's form, checked with nothing typed but its overlap, its other settings open.
    raster: {
      route: '#/dev/gallery/schemas',
      then: async (page) => {
        await choosing(page, 'schema', 'scans.raster')
        await page.locator('summary').click()
        await choosing(page, 'autofocus', 'Every')
        await page.locator('[data-field="overlap"] input').fill('0.1')
        await page.getByRole('button', { name: 'Check' }).click()
      },
    },
    // A list of places, and a refusal at the field it names.
    places: {
      route: '#/dev/gallery/schemas',
      then: async (page) => {
        await choosing(page, 'schema', 'scans.positions')
        for (const name of ['edge', 'middle']) {
          await page.getByRole('button', { name: 'Add' }).click()
          await page.locator('[data-field$=".name"] input').last().fill(name)
        }
        await page.getByLabel('A refusal').fill('its name is taken')
      },
    },
  },
  'p4.07c2': {
    // A workflow of an extension's, run from its form, with its dataset's link.
    done: {
      route: '#/scan',
      then: async (page) => {
        await act(page, '/datasets/create_project', { name: 'p' })
        await act(page, '/pipeline/save_recipe', { recipe: VIEW })
        await choosing(page, 'runs', 'fixture.does')
        await page.locator('[data-field="x"] input').fill('2345')
        await page.locator('[data-offer] button:enabled', { hasText: 'Run' }).click()
        await page.locator('[data-run="succeeded"]').waitFor({ timeout: 60_000 })
        await closeNotices(page)
      },
    },
    // A panel of an extension's, refused by the server at the field it names.
    refused: {
      route: '#/scan',
      then: async (page) => {
        await choosing(page, 'runs', 'A tour')
        await page.locator('[data-offer] button', { hasText: 'Do it' }).click()
        await page.locator('[data-field="x"] > .error').waitFor()
        await page.locator('[data-offer] button:enabled').waitFor()
        await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)))
      },
    },
  },
  'p4.07b2': {
    // Focus found from 5 µm above it, and its curve.
    found: { route: '#/control', then: (page) => focusing(page, 1007) },
    // None over bare glass: why, and a flat curve.
    none: {
      route: '#/control',
      then: async (page) => {
        await act(page, '/simulation/unload', null)
        await focusing(page, 1010)
      },
    },
    // Another, as it runs: the last one's curve, faded.
    running: {
      route: '#/control',
      then: async (page) => {
        await act(page, '/simulation/load', { seed: 1 })
        await focusing(page, 1007)
        await page
          .locator('[data-panel="autofocus"] button:enabled', { hasText: 'Autofocus' })
          .click()
        await page.locator('[data-running]', { hasText: /: [6-9] of/ }).waitFor()
        await closeNotices(page)
      },
    },
  },
  'p4.07b': {
    // An area's scan paused: its tiles taken, the next marked, the stage at the last.
    paused: {
      route: '#/scan',
      then: async (page) => {
        await scanning(page, async () => {
          await typeIn(page, 'area.x1', '2500')
          await typeIn(page, 'area.y1', '2250')
        })
        await page.locator('[data-run="running"]').waitFor()
        await act(page, '/scan/pause', null)
        await page.locator('[data-run="paused"]').waitFor()
        await closeNotices(page)
      },
    },
    // One an alarm stopped: the tile it was at, and why. The stage is homed after it.
    failed: {
      route: '#/scan',
      then: async (page) => {
        await act(page, '/simulation/inject', { imperfection: 'stage_alarm' })
        await page.locator('[data-run="paused"]').waitFor()
        await act(page, '/scan/resume', null)
        await page.locator('[data-run="failed"]').waitFor({ timeout: 30_000 })
        await closeNotices(page)
      },
    },
    // Planes taken, all of them: what was made, and its link.
    done: {
      route: '#/scan',
      then: async (page) => {
        await act(page, '/stage/home', {})
        await act(page, '/stage/move_to', { x: 2000, y: 2000, z: 1002 })
        await scanning(page, () => page.getByRole('button', { name: 'Planes here' }).click())
        await page.locator('[data-run="succeeded"]').waitFor({ timeout: 60_000 })
        await closeNotices(page)
      },
    },
  },
  'p4.07a3': {
    // A project's name refused, in the server's words, its dialog still open.
    refused: {
      route: '#/scan',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
        await closeNotices(page)
        await page.getByRole('button', { name: 'New project…' }).click()
        const name = page.locator('[data-field="newProject"] input')
        await name.fill('liver/2026')
        await name.press('Enter')
        await page.locator('[data-field="newProject"] .error').waitFor()
      },
    },
    // One made and chosen, the dataset named; the pixel size nominal, and the disk too full.
    warnings: {
      route: '#/scan',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.route('**/system/disks', (route) =>
          route.fulfill({
            json: [{ role: 'data', path: '/var/lib/tetera', total: 2 ** 40, free: 18 * 2 ** 20 }],
          }),
        )
        await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
        await closeNotices(page)
        await typeIn(page, 'area.x1', '2500')
        await typeIn(page, 'area.y1', '2250')
        await page.getByRole('button', { name: 'New project…' }).click()
        const name = page.locator('[data-field="newProject"] input')
        await name.fill('Liver')
        await name.press('Enter')
        await page.getByRole('dialog').waitFor({ state: 'detached' })
        await page.locator('[data-field="name"] input').fill('Slide 4, the left edge')
        await page.locator('[data-warning="disk"]').waitFor({ timeout: 30_000 })
        await page.locator('[data-plan="planned"]').waitFor()
        await page.locator('[data-field="name"]').scrollIntoViewIfNeeded()
      },
    },
  },
  'p4.07a2': {
    // An area's map: its tiles, the way between them, and the stage at the first corner.
    map: {
      route: '#/scan',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
        await closeNotices(page)
        await typeIn(page, 'area.x1', '2500')
        await typeIn(page, 'area.y1', '2250')
        await page.locator('[data-plan="planned"]').waitFor()
      },
    },
    // A z range's ruler, the stage among its planes.
    ruler: {
      route: '#/scan',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
        await closeNotices(page)
        await page.getByRole('button', { name: 'A z range' }).click()
        await page.locator('[data-ruler]').waitFor()
        await page.locator('[data-plan="planned"]').waitFor()
      },
    },
  },
  'p4.07a': {
    // An area with every choice open, and what it will take.
    area: {
      route: '#/scan',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
        await closeNotices(page)
        await typeIn(page, 'area.x1', '2500')
        await typeIn(page, 'area.y1', '2250')
        await page.getByRole('button', { name: 'Every few tiles' }).click()
        await page.getByRole('button', { name: "The scan's own" }).click()
        await page.locator('[data-plan="planned"]').waitFor()
      },
    },
    // A z range, one end refused as typed: what it will take waits.
    'z-range': {
      route: '#/scan',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
        await closeNotices(page)
        await page.getByRole('button', { name: 'A z range' }).click()
        await typeIn(page, 'range.from', '-5')
        await page.locator('[data-plan="unsettled"]').waitFor()
      },
    },
    // Planes here, with no objective fitted: the server's refusal. Last, as the server keeps it.
    refused: {
      route: '#/scan',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.locator('[data-plan="planned"]').waitFor({ timeout: 30_000 })
        await page.getByRole('button', { name: 'Planes here' }).click()
        await act(page, '/objective/remove', null)
        await page.locator('[data-plan="refused"]').waitFor()
        await closeNotices(page)
      },
    },
  },
  'p4.06c3': {
    // Without a calibration: what a double-click says. First, as the server keeps the next one's.
    uncalibrated: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await streaming(page)
        await closeNotices(page)
        const box = (await page.locator('.live canvas').boundingBox())!
        await page.mouse.dblclick(box.x + 0.7 * box.width, box.y + 0.4 * box.height)
        await page.getByText(/^Warning: A double-click centres/).waitFor()
      },
    },
    // The pixel's size calibrated on the simulator: the pad's ways named for the image, one's
    // name shown, its hint, and a nucleus centred under the crosshair by a double-click.
    calibrated: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await streaming(page)
        await act(page, '/calibration/pixel_size', {})
        await page.locator('.live[data-nominal="false"]').waitFor({ timeout: 60_000 })
        await page.locator('[data-overlay-switch="crosshair"]').click()
        const box = (await page.locator('.live canvas').boundingBox())!
        await page.mouse.dblclick(box.x + 0.422 * box.width, box.y + 0.222 * box.height)
        await closeNotices(page)
        await page.locator('[data-pad]').scrollIntoViewIfNeeded()
        await page.locator('[data-way="x+"]').hover()
        await page.locator('.ui-tooltip').waitFor()
      },
    },
  },
  'p4.06c2': {
    // The live view in µm, 20x fitted, nominal: its scale bar, and the pointer over a nucleus,
    // the frame pixel's size and the cursor's place among its numbers.
    nominal: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await streaming(page)
        await closeNotices(page)
        await page.locator('.live .scale').waitFor()
        await pointAt(page, 0.25, -0.2)
      },
    },
    // The pixel's size calibrated on the simulator, the view zoomed in two notches: the
    // calibration's, its scale bar shorter in µm.
    calibrated: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await streaming(page)
        await act(page, '/calibration/pixel_size', {})
        await page.locator('.live[data-nominal="false"]').waitFor({ timeout: 60_000 })
        await closeNotices(page)
        const box = (await page.locator('.live canvas').boundingBox())!
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
        await page.mouse.wheel(0, -200)
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.zoom) > 1.5,
        )
        await pointAt(page, -0.1, 0.15)
      },
    },
  },
  'p4.06c': {
    // The objective and the light panels: 10x fitted, the light at 40 % and 4,500 K, the live
    // view streaming; the panels scrolled into view.
    optics: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const put = (path: string, value: unknown) =>
          page.request.put(new URL(path, page.url()).href, {
            headers: { 'content-type': 'application/json' },
            data: JSON.stringify(value),
          })
        await put('/objective/fitted', '10x')
        await put('/illumination/intensity', 0.4)
        await put('/illumination/colour_temperature', 4_500)
        const button = page.locator('.live .bar button:enabled').first()
        await button.waitFor()
        if ((await button.textContent())?.includes('Start')) await button.click()
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        await closeNotices(page)
        await page.mouse.move(0, 0)
        const light = page.locator('[data-panel="light"]')
        await light
          .locator('[data-field="intensity"] input')
          .and(page.locator('[aria-valuenow="40"]'))
          .waitFor()
        await light.scrollIntoViewIfNeeded()
      },
    },
    // A scan running: the pane names it under the title, and the camera's fields wait.
    held: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        await act(page, '/datasets/create_project', { name: 'pictures' })
        await act(page, '/scan/scan', {
          project: 'pictures',
          name: 'held',
          pattern: { kind: 'z_range', from: 100, to: 400, step: 10 },
        })
        await page.locator('[data-held]').filter({ hasText: 'scan' }).waitFor({ timeout: 10_000 })
        await closeNotices(page)
        await page.mouse.move(0, 0)
        await page.locator('.pane').evaluate((pane) => pane.scrollTo(0, 0))
      },
    },
  },
  'p4.06b2': {
    // The stage jogging along x, *+x* held by the pointer past its hold, the live view streaming
    // and its frames sliding; the pad scrolled into view. A notice of the debug server's camera
    // dropping frames may come while it jogs, and stays: a click to close it would end the hold.
    jog: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const button = page.locator('.live .bar button:enabled').first()
        await button.waitFor()
        if ((await button.textContent())?.includes('Start')) await button.click()
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        await closeNotices(page)
        const pad = page.locator('[data-pad]')
        await pad.scrollIntoViewIfNeeded()
        const box = (await pad.locator('[data-way="x+"]').boundingBox())!
        await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
        await page.mouse.down()
        const state = page.locator('[data-panel="stage"] [data-state] dd')
        await state.filter({ hasText: 'Jogging' }).waitFor({ timeout: 10_000 })
        await page.waitForFunction(
          () =>
            Number(document.querySelector('[data-panel="stage"] [data-axis="x"] dd')?.textContent) >
            4_000,
          null,
          { timeout: 10_000 },
        )
      },
    },
    // The pad reached from the keyboard: *+x* focused, its tooltip in the empty cell above it,
    // the step for x and y 1,000.
    pad: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const pad = page.locator('[data-pad]')
        await pad.waitFor()
        await page.mouse.move(0, 0)
        await closeNotices(page)
        await pad.locator('[data-steps="xy"]').getByText('1,000', { exact: true }).click()
        await tabTo(page, '[data-pad] [data-way="x-"]')
        await pad.scrollIntoViewIfNeeded()
        await page.locator('.ui-tooltip').waitFor()
      },
    },
  },
  'p4.06a2': {
    // The live view cropped: the ROI drawn with Shift around two nuclei, then *Crop to ROI*, the
    // camera reading out that region alone and the view fitting it, the ROI placed afresh on
    // it; *Whole sensor* focused from the keyboard. The notice of the debug server's camera
    // dropping frames closed.
    crop: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const button = page.locator('.live .bar button:enabled').first()
        await button.waitFor()
        if ((await button.textContent())?.includes('Start')) await button.click()
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        await page.getByRole('button', { name: 'ROI', exact: true }).click()
        const canvas = page.locator('.live canvas')
        const box = (await canvas.boundingBox())!
        await page.keyboard.down('Shift')
        await page.mouse.move(box.x + box.width * 0.27, box.y + box.height * 0.2)
        await page.mouse.down()
        await page.mouse.move(box.x + box.width * 0.44, box.y + box.height * 0.52, { steps: 5 })
        await page.mouse.up()
        await page.keyboard.up('Shift')
        await page.getByRole('button', { name: 'Crop to ROI' }).click()
        await page.getByRole('button', { name: 'Whole sensor' }).waitFor({ state: 'visible' })
        await page.waitForFunction(
          () => document.querySelector<HTMLElement>('.live')?.dataset.frame !== '456×304',
          null,
          { timeout: 30_000 },
        )
        const drawn = Number(await page.locator('.live').getAttribute('data-drawn'))
        await page.waitForFunction(
          (after) => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= after,
          drawn + 5,
          { timeout: 30_000 },
        )
        await page.locator('.statistics[data-statistics="shown"]').waitFor({ timeout: 30_000 })
        await page.mouse.move(0, 0)
        await closeNotices(page)
        await page.getByRole('button', { name: 'Whole sensor' }).focus()
        await page.keyboard.press('Shift')
      },
    },
  },
  'p4.06a': {
    // The Control tab streaming, the camera panel beside the live view: the exposure typed in
    // it, 6.3 ms, and taken while the camera streams, the frames darker for it; the mode's
    // chooser focused from the keyboard. The notice of the debug server's camera dropping
    // frames closed.
    camera: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const button = page.locator('.live .bar button:enabled').first()
        await button.waitFor()
        if ((await button.textContent())?.includes('Start')) await button.click()
        const exposure = page.locator('[data-field="exposure"] input')
        await exposure.fill('6.3')
        await exposure.press('Enter')
        const shown = new URL('/camera/last_frame', page.url()).href
        for (let tries = 0; tries < 300; tries += 1) {
          const frame = (await (await page.request.get(shown)).json()) as { exposure?: number }
          if (frame?.exposure === 6.3) break
          await new Promise((done) => setTimeout(done, 100))
        }
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        await page.locator('.connection-word[data-state="online"]').waitFor()
        await page.mouse.move(0, 0)
        await closeNotices(page)
        await page.locator('[data-field="mode"] [role="combobox"]').focus()
        await page.keyboard.press('Shift')
      },
    },
  },
  'p4.05b3': {
    // The live view zoomed in a step, the histogram, saturation and the profiles on: exposed for
    // 6.3 ms, against the simulator's 10, so the brightest glass saturates and the rest doesn't;
    // the profiles through a point picked by a click on a nucleus, drawn once the server's
    // statistics are through it; the point's handle focused from the keyboard. The notice of the
    // debug server's camera dropping frames closed.
    readings: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const button = page.locator('.live .bar button:enabled').first()
        await button.waitFor()
        // Stopped, as the camera took an exposure only while stopped before P4.06a.
        if ((await button.textContent())?.includes('Stop')) {
          await button.click()
          await page.locator('.live .bar button:enabled', { hasText: 'Start' }).waitFor()
        }
        const status = await page.evaluate(async () => {
          const put = await fetch('/camera/exposure', {
            method: 'PUT',
            headers: { 'content-type': 'application/json' },
            body: JSON.stringify(6.3),
          })
          return put.status
        })
        if (status !== 201) throw new Error(`the exposure wasn't taken: ${status}`)
        await button.click()
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        const canvas = page.locator('.live canvas')
        await canvas.focus()
        await page.keyboard.press('+')
        for (const name of ['Histogram', 'Saturation', 'Profiles'])
          await page.getByRole('button', { name, exact: true }).press('Enter')
        const box = (await canvas.boundingBox())!
        await page.mouse.click(box.x + box.width * 0.34, box.y + box.height * 0.3)
        await page
          .locator('[data-overlay="profiles"][data-profiles="shown"]')
          .waitFor({ timeout: 30_000 })
        await page.locator('[data-overlay="histogram"] polyline').first().waitFor()
        await page.mouse.move(0, 0)
        await closeNotices(page)
        await page.locator('[data-overlay="point"]').focus()
        await page.keyboard.press('Shift')
      },
    },
  },
  'p4.05b2': {
    // The live view zoomed in two steps, its crosshair and ROI on: the ROI drawn with Shift
    // around two nuclei, begun inside the one first placed, its statistics the server's, and its
    // handle focused from the keyboard. The notice of the debug server's camera dropping frames closed.
    overlays: {
      route: '#/control',
      then: async (page) => {
        await page.setViewportSize({ width: 1440, height: 900 })
        const button = page.locator('.live .bar button:enabled').first()
        await button.waitFor()
        if ((await button.textContent())?.includes('Start')) await button.click()
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        const canvas = page.locator('.live canvas')
        await canvas.focus()
        for (let i = 0; i < 2; i += 1) await page.keyboard.press('+')
        await page.getByRole('button', { name: 'Crosshair' }).click()
        await page.getByRole('button', { name: 'ROI', exact: true }).click()
        const box = (await canvas.boundingBox())!
        await page.keyboard.down('Shift')
        await page.mouse.move(box.x + box.width * 0.38, box.y + box.height * 0.45)
        await page.mouse.down()
        await page.mouse.move(box.x + box.width * 0.22, box.y + box.height * 0.12, { steps: 5 })
        await page.mouse.up()
        await page.keyboard.up('Shift')
        await page.locator('.statistics[data-statistics="shown"]').waitFor({ timeout: 30_000 })
        await page.mouse.move(0, 0)
        await closeNotices(page)
        await page.locator('[data-overlay="roi"]').focus()
        await page.keyboard.press('Shift')
      },
    },
  },
  'p4.05a': {
    // The live view: the simulator's slide as the camera streams it, and the view's numbers; the
    // notice of the debug server's camera dropping frames closed.
    live: {
      route: '#/dev/gallery',
      then: async (page) => {
        await act(page, '/camera/start_streaming', null)
        await page.goto(new URL('#/control', page.url()).href)
        await page.setViewportSize({ width: 1440, height: 900 })
        await page.waitForFunction(
          () => Number(document.querySelector<HTMLElement>('.live')?.dataset.drawn) >= 5,
          null,
          { timeout: 30_000 },
        )
        await closeNotices(page)
        await page.mouse.move(0, 0)
      },
    },
  },
  'p4.04b2': {
    // The status panel with jobs: running, queued, and ended each way, one's log open.
    jobs: { route: '#/dev/gallery', then: withJobs },
  },
}

/** The run's summary under the picture, its page shown in its frame: the run made first if
 * `make`, or else made by an earlier picture. */
async function summaryShown(page: Page, make: boolean) {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  if (make) await found(page, 2_000, { tabled: true })
  await viewing(page, 'cortex')
  await page.locator('[data-layer="outlines"]').getByRole('checkbox').click()
  const under = page.getByRole('group', { name: 'Under the picture' })
  await under.getByRole('button', { name: 'summary' }).click()
  await page.frameLocator('iframe[data-report]').locator('table').waitFor()
  await page.locator('canvas.outlines[data-drawn="2000"]').waitFor()
  await page.locator('.status-indicator[data-level="ok"]').waitFor({ timeout: 60_000 })
  await closeNotices(page)
  await page.mouse.move(0, 0)
}

/** *Make on…* for Recognition's summary, its result chosen; and, if `made`, made, and A dataset's
 * summary made of the capture, both followed to their end. The capture and its result are made
 * once, for the theme's first picture. */
async function making(page: Page, made: boolean) {
  const projects = (await (
    await page.request.get(new URL('/datasets/projects', page.url()).href)
  ).json()) as { name: string }[]
  if (!projects.some(({ name }) => name === 'Kidney')) await found(page, 60, { tabled: true })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.reload()
  await online(page)
  const make = async (template: string, result: boolean) => {
    await page.getByRole('button', { name: `Make ${template} on…`, exact: true }).click()
    const dialog = page.getByRole('dialog')
    await dialog.locator(`[data-dataset]`).nth(1).waitFor()
    const one = dialog
      .locator('[data-dataset]')
      .filter(result ? { hasText: 'a result' } : { hasNotText: 'a result' })
    await one.getByRole('checkbox').click()
    return dialog
  }
  const dialog = await make("Recognition's summary", true)
  if (!made) return void (await dialog.getByRole('button', { name: 'Make one' }).focus())
  await dialog.getByRole('button', { name: 'Make one', exact: true }).click()
  await dialog.waitFor({ state: 'hidden' })
  await (await make("A dataset's summary", false)).getByRole('button', { name: 'Make one' }).click()
  await page.locator('[data-made][data-state="succeeded"]').nth(1).waitFor({ timeout: 60_000 })
  await closeNotices(page)
  await page.getByRole('link', { name: 'See the report' }).first().focus()
}

/** The settings with a data folder kept for the next start and a log filter in force, and the
 * restart asked for, if `asking`. */
async function settingsKept(page: Page, asking: boolean): Promise<void> {
  await online(page)
  await act(page, '/settings/set_roots', { data: '/srv/tetera/data' })
  await act(page, '/settings/set_log_filter', { filter: 'info,tetera_api=debug' })
  const restart = page.locator('[data-panel="restart"]')
  await restart.waitFor()
  // In force, as the field says: its example names the same, so the start of its hint.
  await page
    .locator('[data-field="filter"] .hint', { hasText: 'In force now: info,tetera_api=debug.' })
    .waitFor()
  if (!asking) return void (await restart.getByRole('button').focus())
  await restart.getByRole('button', { name: 'Restart Tetera…' }).click()
  await page.getByRole('alertdialog').locator('code').first().waitFor()
}

/** The phases whose pictures run the fixture extension's workflow. */
const FIXTURE: ReadonlySet<string> = new Set([
  'p4.11b3',
  'p4.10d5',
  'p4.04b2',
  'p4.07c2',
  'p4.08b3',
  'p4.10b',
  'p4.10b2',
  'p4.10d',
])

const THEMES = ['light', 'dark'] as const

const phase = process.argv[2] ?? ''
const pages = PAGES[phase]
if (!pages) {
  process.stderr.write(
    `usage: npm run screenshots -- <phase>, one of: ${Object.keys(PAGES).join(', ')}\n`,
  )
  process.exit(2)
}

/** The phases whose pictures need one of the repository's own extensions, by its crate. */
const OWN: Record<string, string> = {
  'p4.10c': 'ext-volume',
  'p4.10c2': 'ext-volume',
  'p4.10c3': 'ext-depth',
  'p4.10c4': 'ext-depth',
}
const out = resolve(import.meta.dirname, '../../docs/m4/notes/img')
await mkdir(out, { recursive: true })
/** A server for one theme's pictures, so each starts the same: with the fixture extension
 * installed, and loaded at its next start, for a phase that needs it. */
async function serve(): Promise<Server> {
  // The Logging tab's pictures show the log's file.
  const first = await startServer({ log: phase === 'p4.11c' })
  const own = OWN[phase]
  if (!FIXTURE.has(phase) && own === undefined) return first
  try {
    const given =
      phase === 'p4.07c2'
        ? await workflowPackage()
        : own !== undefined
          ? await ownPackage(own)
          : undefined
    await installFixture(first.url, given)
  } finally {
    await first.stop()
  }
  return startServer({ folder: first.folder })
}

const browser = await chromium.launch()
try {
  for (const theme of THEMES) {
    const server = await serve()
    try {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        colorScheme: theme,
      })
      const page = await context.newPage()
      for (const [name, shot] of Object.entries(pages)) {
        const route = typeof shot === 'string' ? shot : shot.route
        // A fresh page for each: a route that differs from the last only in its hash doesn't load.
        await page.goto('about:blank')
        await page.goto(`${server.url}/${route}`)
        await page.waitForLoadState('networkidle')
        // The viewport made as tall as the page, and a plain picture of it: Playwright's whole-page
        // mode lays the page out again mid-picture in headless Chromium, with the monospace text
        // in another font, and cut the gallery's last 40 px. What is opened, after.
        const height = await page.evaluate(() => document.documentElement.scrollHeight)
        await page.setViewportSize({ width: 1440, height: Math.max(900, height) })
        if (typeof shot !== 'string') await shot.then(page)
        const file = join(out, `${phase}-${name}-${theme}.png`)
        await page.screenshot({ path: file })
        await page.setViewportSize({ width: 1440, height: 900 })
        process.stdout.write(`${file}\n`)
      }
      await context.close()
    } finally {
      await server.stop()
      await removeServer(server)
    }
  }
} finally {
  await browser.close()
}
