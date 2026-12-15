// `npm run budgets -- [url]` (P4.12b, Q94): the app's budgets, measured against a server already
// running, as `cargo xtask perf` runs it: the release one, serving the app's build. Each measure
// is a `perf: <key> <value> <unit>` line, which `perf` reads and judges; outside the specs, as
// timings under the gates' load are noise (OScope's ADR-0059).
// - The bundles, from `dist/`, each file gzipped as a server would send it: what the page loads
//   first (its entry script, the scripts it preloads and its stylesheets), the largest chunk, and
//   the whole app.
// - The first frame after opening the Control tab, the camera streaming: from the page's
//   navigation to the live view's first frame drawn, each in a browser cache of its own; the
//   median of five.
// - The live view's rate: of the frames the camera made while 300 went by, the share drawn; before
//   anything is captured, and after the burst below.
// - A cold deep zoom, sharp: a full-screen view never seen, as OScope's ADR-0059 has it. In each
//   frame of a burst of 20, shown whole and sharp, four presses of + (five times as near, about
//   its middle), from the first press to the viewer's `data-sharp` again, its tiles for the view
//   all drawn; the median of 20. The frame's first look, which develops it (Q88), isn't timed.
// Exposure to the page is `npm run latency`'s.

import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { gzipSync } from 'node:zlib'
import { chromium, type Page } from '@playwright/test'

const url = process.argv[2] ?? 'http://127.0.0.1:8310'
const dist = join(import.meta.dirname, '..', 'dist')
const say = (line: string) => process.stdout.write(`${line}\n`)
const perf = (key: string, value: number, unit: string) =>
  say(`perf: ${key} ${value.toFixed(unit === 'kB' ? 1 : 0)} ${unit}`)
const median = (values: number[]) => [...values].sort((a, b) => a - b)[values.length >> 1]!

/** A file of the build, gzipped: its size, kB. */
const gzipped = (path: string) => gzipSync(readFileSync(join(dist, path))).length / 1000

/** Every file of the build a browser may fetch, by its path in it: not the source maps, nor the
 * records beside them, such as `.packages.json`. */
function files(dir = ''): string[] {
  return readdirSync(join(dist, dir)).flatMap((name) => {
    const path = join(dir, name)
    if (name.startsWith('.') || name.endsWith('.map')) return []
    return statSync(join(dist, path)).isDirectory() ? files(path) : [path]
  })
}

/** What the page loads before the app runs: the paths its scripts, preloads and stylesheets name. */
function entry(html: string): string[] {
  const named = [...html.matchAll(/<(?:script|link)\b[^>]*>/g)].flatMap(([tag]) => {
    const kind = /\brel="(modulepreload|stylesheet)"/.exec(tag)?.[1]
    const path = /\b(?:src|href)="\/?([^"]+)"/.exec(tag)?.[1]
    return path !== undefined && (tag.startsWith('<script') || kind !== undefined) ? [path] : []
  })
  return [...new Set(named)]
}

/** Runs the action at `path` with `input` to its end, as the app's `act` does: its output. Plain
 * `fetch`, as node runs this script without a bundler to read the app's own modules. */
async function act(path: string, input: unknown): Promise<unknown> {
  const answer = await fetch(`${url}${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(input),
  })
  if (!answer.ok) throw new Error(`${path}: ${answer.status} ${await answer.text()}`)
  let now = (await answer.json()) as { id: string; status: string; output?: unknown }
  while (!['completed', 'cancelled', 'error'].includes(now.status)) {
    await new Promise((wait) => setTimeout(wait, 50))
    now = (await (await fetch(`${url}/action_invocations/${now.id}`)).json()) as typeof now
  }
  if (now.status !== 'completed') throw new Error(`${path}: ${JSON.stringify(now)}`)
  return now.output
}

/** A burst of `frames` captured into `project`: its dataset's id and name, once it is kept. */
async function burstOf(project: string, frames: number) {
  const name = `a burst ${Date.now()}`
  const job = (await act('/capture/capture', {
    project,
    name,
    kind: { kind: 'burst', count: frames },
  })) as { id: string }
  for (;;) {
    const { state, error } = (await act('/jobs/get', { id: job.id })) as Record<string, string>
    if (state === 'succeeded') break
    if (state === 'failed' || state === 'cancelled') throw new Error(`the burst ${state}: ${error}`)
    await new Promise((wait) => setTimeout(wait, 100))
  }
  const listed = (await act('/datasets/list', { project })) as { id: string; name: string }[]
  return listed.find((one) => one.name === name)!
}

/** The frames drawn and the last sequence the live view had, as its attributes say. */
const live = (page: Page) =>
  page.evaluate(() => {
    const view = document.querySelector('[data-drawn]')
    return {
      drawn: Number(view?.getAttribute('data-drawn') ?? 0),
      sequence: Number(view?.getAttribute('data-sequence') ?? 0),
      at: performance.now(),
    }
  })

/** Of the frames the camera made while 300 went by, the share `page`'s live view drew, as `key`;
 * and the two rates, said. */
async function share(page: Page, key: string) {
  const from = await live(page)
  await page.waitForFunction(
    (sequence) =>
      Number(document.querySelector('[data-drawn]')?.getAttribute('data-sequence') ?? 0) >=
      sequence + 300,
    from.sequence,
    { timeout: 60_000 },
  )
  const to = await live(page)
  const [made, drawn] = [to.sequence - from.sequence, to.drawn - from.drawn]
  const second = (to.at - from.at) / 1000
  say(
    `${key}: the camera made ${(made / second).toFixed(1)} frames a second, and the view drew ${(drawn / second).toFixed(1)}`,
  )
  perf(key, (100 * drawn) / made, '%')
}

// The bundles.
const all = files()
perf(
  'app.entry.gzip',
  entry(readFileSync(join(dist, 'index.html'), 'utf8'))
    .map(gzipped)
    .reduce((a, b) => a + b, 0),
  'kB',
)
perf(
  'app.chunk.largest.gzip',
  Math.max(...all.filter((path) => path.endsWith('.js')).map(gzipped)),
  'kB',
)
perf(
  'app.total.gzip',
  all.map(gzipped).reduce((a, b) => a + b, 0),
  'kB',
)

await act('/camera/start_streaming', {})
const browser = await chromium.launch()
try {
  // The first frame, each load in a context of its own: nothing cached.
  const first: number[] = []
  for (let n = 0; n < 5; n++) {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } })
    const page = await context.newPage()
    await page.goto(`${url}/#/control`)
    first.push(
      Number(
        await (
          await page.waitForFunction(
            () =>
              Number(document.querySelector('[data-drawn]')?.getAttribute('data-drawn') ?? 0) >=
                1 && performance.now(),
            undefined,
            { timeout: 30_000 },
          )
        ).jsonValue(),
      ),
    )
    // The live view's rate on the last, before anything is captured.
    if (n === 4) await share(page, 'app.live.share')
    await context.close()
  }
  perf('app.control.first_frame', median(first), 'ms')

  // A cold deep zoom: in each frame of a burst of 20, from the whole frame, sharp, to five times
  // as near about its middle, a view never seen; with less motion, so the view goes there at once.
  // Its project made, unless a run before made it.
  const projects = (await (await fetch(`${url}/datasets/projects`)).json()) as { name: string }[]
  if (!projects.some(({ name }) => name === 'Budgets'))
    await act('/datasets/create_project', { name: 'Budgets' })
  const burst = await burstOf('Budgets', 20)
  const page = await browser.newPage({
    viewport: { width: 1440, height: 900 },
    reducedMotion: 'reduce',
  })
  await page.goto(`${url}/#/gallery/${burst.id}`)
  await page.locator('h2', { hasText: burst.name }).waitFor()
  const deep = page.locator('.deep')
  // Each time the viewer's sharpness changes, and when the first key of a zoom was pressed.
  await page.evaluate(() => {
    const seen: Record<string, unknown> = { changes: [] as [string, number][] }
    Object.assign(window, { seen })
    document.addEventListener('keydown', ({ key }) => {
      if (key === '+') seen.pressed ??= performance.now()
    })
  })
  const zoomed: number[] = []
  for (let frame = 1; frame <= 20; frame++) {
    await page.evaluate(([id, frame]) => (location.hash = `#/gallery/${id}/view/${frame}`), [
      burst.id,
      frame,
    ] as const)
    // Shown whole and sharp: its frame developed, not timed (Q88).
    await page.waitForFunction(
      (frame) => {
        const viewer = document.querySelector('.deep')
        return (
          viewer?.getAttribute('aria-busy') === 'false' &&
          viewer.getAttribute('data-shown')?.includes(`"frame":${frame - 1}}`) === true &&
          viewer.getAttribute('data-sharp') === 'true'
        )
      },
      frame,
      { timeout: 30_000 },
    )
    const whole = await deep.getAttribute('data-scale')
    await deep.focus()
    await page.evaluate(() => {
      const viewer = document.querySelector('.deep')!
      const seen = (window as unknown as { seen: { changes: [string, number][] } }).seen
      Object.assign(seen, { changes: [], pressed: undefined })
      new MutationObserver(() =>
        seen.changes.push([viewer.getAttribute('data-sharp')!, performance.now()]),
      ).observe(viewer, { attributes: true, attributeFilter: ['data-sharp'] })
    })
    for (let n = 0; n < 4; n++) await deep.press('+')
    // Unsharp as the view moves, then sharp: from the first key to that.
    const sharp = await page.waitForFunction(
      () => {
        const { changes, pressed } = (
          window as unknown as { seen: { changes: [string, number][]; pressed: number } }
        ).seen
        const moved = changes.findIndex(([now]) => now === 'false')
        const came = moved < 0 ? undefined : changes.slice(moved).find(([now]) => now === 'true')
        return came !== undefined && came[1] - pressed
      },
      undefined,
      { timeout: 30_000, polling: 'raf' },
    )
    zoomed.push(Number(await sharp.jsonValue()))
    // Whole again, before the next frame: that it opens whole.
    await deep.press('0')
    await page.waitForFunction(
      (whole) => {
        const viewer = document.querySelector('.deep')
        return (
          viewer?.getAttribute('data-scale') === whole &&
          viewer.getAttribute('data-sharp') === 'true'
        )
      },
      whole,
      { timeout: 30_000 },
    )
  }
  perf('app.deepzoom.cold', median(zoomed), 'ms')

  // The live view's rate again, after the burst: a capture leaves the server's preview slower,
  // with the camera's settings as they were (P4.12b's notes).
  await page.goto(`${url}/#/control`)
  await page.waitForFunction(
    () => Number(document.querySelector('[data-drawn]')?.getAttribute('data-drawn') ?? 0) >= 1,
    undefined,
    { timeout: 30_000 },
  )
  await share(page, 'app.live.share.after_capture')
} finally {
  await browser.close()
  await act('/camera/stop_streaming', {})
}
