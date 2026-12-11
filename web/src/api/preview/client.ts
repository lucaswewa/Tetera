// The preview on the page's side (P4.05a, ADR-0040): a worker holds the stream; the page holds at
// most one frame not yet drawn, a newer one replacing it, draws it at the next animation frame,
// and only then has it acknowledged, so the server never runs more than two frames ahead of what
// is on the screen. Its numbers: the rate, the server's latency and the page's own part, and
// whether the stream has gone quiet.
import { inject, type InjectionKey } from 'vue'
import type { FrameHeader } from './header'
import type { FromWorker, PreviewState, ToWorker } from './stream'

/** The part of a worker the page uses. */
export interface WorkerLike {
  postMessage(message: ToWorker): void
  onmessage: ((event: MessageEvent<FromWorker>) => void) | null
  terminate(): void
}

/** Where previews come from: the stream's address, and a worker for each. */
export interface Previews {
  readonly url: string
  worker(): WorkerLike
}

export const PREVIEWS: InjectionKey<Previews> = Symbol('previews')

/** The previews the app provides. */
export function usePreviews(): Previews {
  const previews = inject(PREVIEWS)
  if (previews === undefined) throw new Error('no previews: the app provides them')
  return previews
}

/** The preview stream's address on the server at `base`. */
export function streamUrl(base: string): string {
  const url = new URL('/preview/stream', base)
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:'
  return url.href
}

/** The browser's previews, from the server at `base`. */
export function browserPreviews(base: string): Previews {
  return {
    url: streamUrl(base),
    worker: () => new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' }),
  }
}

/** What the view shows of the stream. */
export interface PreviewNumbers {
  /** Frames drawn a second, over the last second; 0 with fewer than two. */
  readonly rate: number
  /** The server's latency, from the last frame drawn: exposure to acknowledgement, ms. */
  readonly server: number | undefined
  /** The page's own part for the last frame drawn, from receipt to paint, ms. */
  readonly page: number | undefined
  readonly drawn: number
  /** Frames replaced before they were drawn. */
  readonly replaced: number
  /** The last frame drawn, as its header says. */
  readonly last: FrameHeader | undefined
  /** No frame for three frame gaps, and at least 2 s. */
  readonly stale: boolean
  /** Why the stream stopped, or what the server refused, in its words. */
  readonly refused: string | undefined
}

export const NO_NUMBERS: PreviewNumbers = {
  rate: 0,
  server: undefined,
  page: undefined,
  drawn: 0,
  replaced: 0,
  last: undefined,
  stale: false,
  refused: undefined,
}

/** The least time without a frame before the stream is stale, and how many gaps. */
export const STALE_AFTER = 2_000
export const STALE_GAPS = 3

/** How long a stopping preview waits for its socket's close to go before ending its worker. */
export const CLOSE_WAIT = 1_000

export interface PreviewOptions {
  readonly previews: Previews
  /** Draws a frame. */
  draw(bitmap: ImageBitmap, header: FrameHeader): void
  /** Says the numbers have changed. */
  changed(numbers: PreviewNumbers): void
  /** Runs `run` at the next animation frame; what it returns cancels it. */
  frame?(run: () => void): () => void
  /** ms on the page's clock. */
  now?(): number
  /** Runs `run` after `ms`; what it returns cancels it. */
  later?(run: () => void, ms: number): () => void
}

interface Waiting {
  readonly header: FrameHeader
  readonly bitmap: ImageBitmap
  /** Its time in the worker, ms on the worker's clock. */
  readonly waited: number
  /** When the page took it, ms on the page's clock. */
  readonly arrived: number
}

const animationFrame = (run: () => void) => {
  const id = requestAnimationFrame(run)
  return () => cancelAnimationFrame(id)
}
const timer = (run: () => void, ms: number) => {
  const id = setTimeout(run, ms)
  return () => clearTimeout(id)
}

export class PreviewClient {
  readonly #options: PreviewOptions
  readonly #frame: (run: () => void) => () => void
  readonly #now: () => number
  readonly #later: (run: () => void, ms: number) => () => void
  #worker: WorkerLike | undefined
  #state: PreviewState = { width: 0, height: 0 }
  #resting = false
  #waiting: Waiting | undefined
  #shown: Waiting | undefined
  #cancelDraw: (() => void) | undefined
  #cancelStale: (() => void) | undefined
  /** When each of the last second's frames was drawn, and the gap between the last two taken. */
  #draws: number[] = []
  #gap: number | undefined
  #lastArrived: number | undefined
  #numbers: PreviewNumbers = NO_NUMBERS

  constructor(options: PreviewOptions) {
    this.#options = options
    this.#frame = options.frame ?? animationFrame
    this.#now = options.now ?? (() => performance.now())
    this.#later = options.later ?? timer
  }

  get numbers(): PreviewNumbers {
    return this.#numbers
  }

  /** The frame on the screen, to draw again when the view changes. */
  get shown(): { readonly bitmap: ImageBitmap; readonly header: FrameHeader } | undefined {
    return this.#shown
  }

  /** Starts the stream, asking for `state`; resting, if asked to, until `resume`. */
  start(state: PreviewState, resting = false): void {
    if (this.#worker !== undefined) return
    this.#state = state
    this.#resting = resting
    const worker = this.#options.previews.worker()
    this.#worker = worker
    worker.onmessage = (event) => this.#take(event.data)
    if (!resting) this.#open()
  }

  /** Asks for `state` from now on. */
  ask(state: PreviewState): void {
    this.#state = state
    if (!this.#resting) this.#worker?.postMessage({ kind: 'state', state })
  }

  /** Rests: the socket closed, and the server's session with it, until `resume`. */
  rest(): void {
    if (this.#resting || this.#worker === undefined) return
    this.#resting = true
    this.#worker.postMessage({ kind: 'rest' })
    this.#drop()
    this.#cancelStale?.()
    this.#cancelStale = undefined
    this.#update({ stale: false })
  }

  resume(): void {
    if (!this.#resting || this.#worker === undefined) return
    this.#resting = false
    this.#open()
  }

  /** Stops the stream: the worker ends once its socket's close has gone, or after 1 s. */
  async stop(): Promise<void> {
    const worker = this.#worker
    if (worker === undefined) return
    this.#worker = undefined
    this.#drop()
    this.#cancelStale?.()
    this.#shown?.bitmap.close()
    this.#shown = undefined
    await new Promise<void>((done) => {
      const cancel = this.#later(done, CLOSE_WAIT)
      worker.onmessage = (event) => {
        if (event.data.kind === 'frame') event.data.bitmap.close()
        if (event.data.kind !== 'closed') return
        cancel()
        done()
      }
      worker.postMessage({ kind: 'close' })
    })
    worker.terminate()
  }

  #open() {
    this.#draws = []
    this.#gap = undefined
    this.#lastArrived = undefined
    this.#worker?.postMessage({ kind: 'open', url: this.#options.previews.url, state: this.#state })
    this.#update({ refused: undefined, stale: false, rate: 0 })
    this.#watchStale()
  }

  #take(message: FromWorker) {
    if (message.kind === 'refused') {
      this.#update({ refused: message.why })
      return
    }
    if (message.kind !== 'frame') return
    if (this.#resting) {
      message.bitmap.close()
      return
    }
    const arrived = this.#now()
    if (this.#lastArrived !== undefined) this.#gap = arrived - this.#lastArrived
    this.#lastArrived = arrived
    const replaced = this.#waiting
    this.#waiting = {
      header: message.header,
      bitmap: message.bitmap,
      waited: message.waited,
      arrived,
    }
    if (replaced !== undefined) {
      replaced.bitmap.close()
      this.#update({ replaced: this.#numbers.replaced + 1 })
    }
    this.#cancelDraw ??= this.#frame(() => this.#draw())
    this.#watchStale()
  }

  /** Draws the frame waiting, then has it acknowledged: never before it is drawn. */
  #draw() {
    this.#cancelDraw = undefined
    const next = this.#waiting
    if (next === undefined || this.#worker === undefined) return
    this.#waiting = undefined
    this.#options.draw(next.bitmap, next.header)
    this.#shown?.bitmap.close()
    this.#shown = next
    this.#worker.postMessage({ kind: 'drawn', sequence: next.header.sequence })
    const now = this.#now()
    this.#draws = [...this.#draws.filter((at) => now - at < 1_000), now]
    const first = this.#draws[0] ?? now
    const rate = this.#draws.length < 2 ? 0 : ((this.#draws.length - 1) * 1_000) / (now - first)
    this.#update({
      rate,
      server: next.header.latency,
      // Two durations, each on one clock: the worker's, then the page's.
      page: next.waited + (now - next.arrived),
      drawn: this.#numbers.drawn + 1,
      last: next.header,
      stale: false,
    })
  }

  /** Says the stream is stale after three frame gaps, and at least 2 s, without a frame. */
  #watchStale() {
    this.#cancelStale?.()
    const wait = Math.max(STALE_AFTER, STALE_GAPS * (this.#gap ?? 0))
    this.#cancelStale = this.#later(() => {
      this.#cancelStale = undefined
      // No frame for 2 s or more: none drawn in the last second (P4.05a′).
      this.#update({ stale: true, rate: 0 })
    }, wait)
  }

  /** Drops the frame waiting, and its drawing. */
  #drop() {
    this.#cancelDraw?.()
    this.#cancelDraw = undefined
    this.#waiting?.bitmap.close()
    this.#waiting = undefined
  }

  #update(change: Partial<PreviewNumbers>) {
    this.#numbers = { ...this.#numbers, ...change }
    this.#options.changed(this.#numbers)
  }
}
