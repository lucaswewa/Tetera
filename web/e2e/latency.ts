// `npm run latency -- [url] [frames] [overlay…]` (P4.05a′, §6.15): the live view's latency, from a
// frame's exposure end to the page's paint, on localhost, against a server already running; `cargo
// xtask app` serves the release one on 8310. The overlays named are switched on first, by their
// buttons' names, as `Histogram Saturation Profiles` (P4.05b″). Outside the specs, as timings
// under the gates' load are noise. It opens the Control tab in Chromium, starts the camera if it
// is stopped, and times each frame drawn:
// - exposure end to paint: the header's exposure end in UTC, from the server's clock, against
//   the page's clock just after the frame is painted. Its Chromium runs in WSL, beside the
//   server, so the two are one clock, but for the server's mapping of its own to UTC, which WSL's
//   steps can move (R11). A browser on Windows has another clock, seconds away (ADR-0040);
// - the server's exposure to acknowledgement, on its clock alone, as the next header says it. The
//   acknowledgement leaves as the frame is drawn, so the two agree when the clocks do: a check
//   on the first. Their medians more than 100 ms apart say the clocks disagree, and no verdict
//   is given (P4.05b).
// It prints `perf: <key>.p95` and `perf: <key>.share`, the share of the camera's frames the page
// got while it timed them, its key `TETERA_LATENCY_KEY`'s: the app's on the simulator unless
// given, and each mode's on the real camera from `cargo xtask perf --camera` (P5.06a).
import { chromium } from '@playwright/test'

const url = process.argv[2] ?? 'http://127.0.0.1:8310'
const frames = Number(process.argv[3] ?? 200)
const overlays = process.argv.slice(4)
const key = process.env.TETERA_LATENCY_KEY ?? 'app.exposure_to_paint'
/** Frames skipped at the start, while the stream and the page settle. */
const SKIPPED = 10
/** §6.15's budget, exposure end to the browser's paint, ms. */
const BUDGET = 100
/** How far the medians of exposure end to paint and the server's exposure to acknowledgement may
 * be apart before the clocks are taken to disagree, ms: the acknowledgement leaves as the frame is
 * drawn, a paint before. */
const AGREE = 100

/** A frame, timed: each on the page's clock, as epoch ms, but `latency`, the server's alone. */
interface Timed {
  sequence: number
  exposureEnd: number
  painted: number
  latency: number | undefined
  width: number
  height: number
}

const percentile = (values: number[], p: number) => {
  const sorted = [...values].sort((a, b) => a - b)
  return sorted[Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length))]!
}
const ms = (value: number) => `${value.toFixed(1)} ms`
const say = (line: string) => process.stdout.write(`${line}\n`)

const browser = await chromium.launch()
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  // Each frame the worker hands over, and the page's acknowledgement once it is drawn; painted
  // when a task after the drawing's runs, the rendering done.
  await page.addInitScript(() => {
    const now = () => performance.timeOrigin + performance.now()
    const timed: unknown[] = []
    const waiting = new Map<number, Record<string, number | undefined>>()
    Object.assign(window, { timed })
    const Given = window.Worker
    window.Worker = class extends Given {
      constructor(...args: ConstructorParameters<typeof Worker>) {
        super(...args)
        this.addEventListener('message', ({ data }: MessageEvent) => {
          if (data?.kind !== 'frame') return
          const { sequence, exposureEndUtc, latency, width, height } = data.header
          waiting.set(sequence, {
            sequence,
            exposureEnd: exposureEndUtc / 1000,
            latency,
            width,
            height,
          })
        })
        const post = this.postMessage.bind(this)
        this.postMessage = ((
          message: { kind?: string; sequence?: number },
          transfer: Transferable[],
        ) => {
          const one = message.kind === 'drawn' ? waiting.get(message.sequence!) : undefined
          if (one !== undefined) {
            waiting.clear()
            setTimeout(() => timed.push({ ...one, painted: now() }))
          }
          post(message, transfer)
        }) as Worker['postMessage']
      }
    }
  })
  await page.goto(`${url}/#/control`)
  const streams = async () => (await (await fetch(`${url}/camera/streaming`)).json()) as boolean
  const started = !(await streams())
  if (started) await page.getByRole('button', { name: 'Start' }).click()
  // From the keyboard: a notice may cover the toolbar's right end.
  for (const name of overlays) await page.getByRole('button', { name, exact: true }).press('Enter')
  const begun = Date.now()
  const count = () => page.evaluate(() => (window as unknown as { timed: unknown[] }).timed.length)
  const delivered = async () =>
    ((await (await fetch(`${url}/camera/frames`)).json()) as { delivered: number }).delivered
  const until = async (n: number) => {
    while ((await count()) < n) await new Promise((wait) => setTimeout(wait, 250))
  }
  await until(SKIPPED)
  const [gotFirst, madeFirst] = [await count(), await delivered()]
  await until(SKIPPED + frames)
  const [gotLast, madeLast] = [await count(), await delivered()]
  const share = (100 * (gotLast - gotFirst)) / Math.max(1, madeLast - madeFirst)
  const seconds = (Date.now() - begun) / 1000
  const all = await page.evaluate(() => (window as unknown as { timed: Timed[] }).timed)
  if (started) await page.getByRole('button', { name: 'Stop' }).click()
  const used = all.slice(SKIPPED, SKIPPED + frames)
  const toPaint = used.map((one) => one.painted - one.exposureEnd)
  const server = used.flatMap((one) => (one.latency === undefined ? [] : [one.latency]))
  const [first] = used
  say(
    `${url}: ${used.length} frames of ${first!.width} × ${first!.height}, about ${(all.length / seconds).toFixed(1)} a second, ${share.toFixed(1)} % of the camera's`,
  )
  for (const [what, values] of [
    ['exposure end to paint', toPaint],
    ["the server's exposure to acknowledgement", server],
  ] as const)
    say(
      `  ${what}: median ${ms(percentile(values, 50))}, 95th percentile ${ms(percentile(values, 95))}, most ${ms(Math.max(...values))}`,
    )
  const p95 = percentile(toPaint, 95)
  const apart = percentile(toPaint, 50) - percentile(server, 50)
  if (server.length > 0 && Math.abs(apart) > AGREE) {
    say(
      `  the clocks disagree by ${ms(apart)}: the server's mapping to UTC has moved since it started, as WSL steps its clock (R11). Start the server again, and measure at once.`,
    )
    process.exitCode = 2
  } else {
    say(`  §6.15, at most ${BUDGET} ms at the 95th percentile: ${p95 <= BUDGET ? 'met' : 'missed'}`)
    // For `cargo xtask perf`, which judges them again (P4.12b).
    say(`perf: ${key}.p95 ${p95.toFixed(1)} ms`)
    say(`perf: ${key}.share ${share.toFixed(1)} %`)
    process.exitCode = p95 <= BUDGET ? 0 : 1
  }
} finally {
  await browser.close()
}
