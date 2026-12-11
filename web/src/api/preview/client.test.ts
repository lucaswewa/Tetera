// The preview on the page's side (P4.05a): one frame waiting, a newer one replacing it, closed and
// counted; drawn at the next animation frame, and only then acknowledged; its numbers, staleness,
// rest, and its end once the socket's close has gone.
import { flushPromises } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { bitmap, fakePreviews, header, type FakeBitmap } from '../../../test/preview'
import type { FrameHeader } from './header'
import { CLOSE_WAIT, PreviewClient, type PreviewNumbers } from './client'

/** A client whose worker, animation frames, clock and timers are by hand. */
function client(resting = false) {
  const { previews, last } = fakePreviews()
  const frames: (() => void)[] = []
  const timers: { run: () => void; at: number; cancelled: boolean }[] = []
  let now = 1_000
  const drawn: { bitmap: FakeBitmap; sequence: number; acked: boolean }[] = []
  const seen: PreviewNumbers[] = []
  const it: PreviewClient = new PreviewClient({
    previews,
    draw: (b, h) => {
      const acked = last().posted.some((m) => m.kind === 'drawn' && m.sequence === h.sequence)
      drawn.push({ bitmap: b as unknown as FakeBitmap, sequence: h.sequence, acked })
    },
    changed: (numbers) => seen.push(numbers),
    frame: (run) => {
      frames.push(run)
      return () => frames.splice(frames.indexOf(run), 1)
    },
    now: () => now,
    later: (run, ms) => {
      const timer = { run, at: now + ms, cancelled: false }
      timers.push(timer)
      return () => (timer.cancelled = true)
    },
  })
  it.start({ width: 800, height: 600 }, resting)
  /** The display's next refresh. */
  const paint = () => frames.splice(0).forEach((run) => run())
  /** Time passes, and what is due runs. */
  const pass = (ms: number) => {
    now += ms
    for (const timer of timers) {
      if (!timer.cancelled && timer.at <= now) {
        timer.cancelled = true
        timer.run()
      }
    }
  }
  /** The worker hands over frame `sequence`, after `waited` ms in it. */
  const arrives = (sequence: number, more: Partial<FrameHeader> = {}, waited = 3) => {
    const made = bitmap()
    last().tell({ kind: 'frame', header: header({ sequence, ...more }), bitmap: made, waited })
    return made
  }
  const numbers = () => it.numbers
  return { client: it, worker: last, paint, pass, arrives, drawn, numbers, seen, frames }
}

describe('the preview on the page', () => {
  it('starts a worker and opens the stream, asking for its state; or rests from the start', () => {
    const { worker } = client()
    expect(worker().posted).toEqual([
      { kind: 'open', url: 'ws://tetera.test/preview/stream', state: { width: 800, height: 600 } },
    ])
    const resting = client(true)
    expect(resting.worker().posted).toEqual([])
    resting.client.resume()
    expect(resting.worker().kinds()).toEqual(['open'])
  })

  it('holds one frame waiting: a newer one replaces it, the older closed and counted', () => {
    const { arrives, paint, drawn, numbers, frames } = client()
    const first = arrives(1)
    const second = arrives(2)
    expect(frames).toHaveLength(1)
    expect(first.closed).toBe(true)
    expect(numbers().replaced).toBe(1)
    paint()
    expect(drawn.map((d) => d.sequence)).toEqual([2])
    expect(second.closed).toBe(false)
    paint()
    expect(drawn).toHaveLength(1)
  })

  it('acknowledges a frame only once it is drawn, and keeps it shown until the next', () => {
    const { client: c, worker, arrives, paint, drawn } = client()
    const first = arrives(7)
    expect(worker().kinds()).toEqual(['open'])
    paint()
    expect(drawn[0]).toMatchObject({ sequence: 7, acked: false })
    expect(worker().posted.at(-1)).toEqual({ kind: 'drawn', sequence: 7 })
    expect(c.shown?.header.sequence).toBe(7)
    arrives(8)
    paint()
    expect(first.closed).toBe(true)
    expect(worker().posted.at(-1)).toEqual({ kind: 'drawn', sequence: 8 })
  })

  it('counts the rate over the last second, the latencies, and the frame', () => {
    const { arrives, paint, pass, numbers } = client()
    for (const [n, gap] of [
      [1, 0],
      [2, 2_000],
      [3, 250],
      [4, 250],
      [5, 250],
    ] as const) {
      pass(gap)
      arrives(n, { latency: 40 + n, lowered: n === 5 }, 3)
      pass(10)
      paint()
    }
    // Drawn at 3,020, 3,280, 3,540 and 3,800 within the last second, not 1,010: three gaps in 780 ms.
    expect(numbers()).toMatchObject({ rate: 3000 / 780, server: 45, page: 13, drawn: 5 })
    expect(numbers().last).toMatchObject({ sequence: 5, lowered: true })
  })

  it('is stale after three frame gaps, at least 2 s, without a frame; and not after one', () => {
    const { arrives, paint, pass, numbers } = client()
    pass(1_999)
    expect(numbers().stale).toBe(false)
    pass(1)
    expect(numbers().stale).toBe(true)
    arrives(1)
    paint()
    expect(numbers().stale).toBe(false)
    pass(1_000)
    arrives(2)
    paint()
    // Three gaps of 1 s.
    pass(2_999)
    expect(numbers().stale).toBe(false)
    pass(1)
    expect(numbers().stale).toBe(true)
    // Four a second, then none: stale after 2 s, and none drawn in the last second.
    for (const sequence of [3, 4, 5]) {
      pass(250)
      arrives(sequence)
      paint()
    }
    expect(numbers().rate).toBe(4)
    pass(2_000)
    expect(numbers()).toMatchObject({ stale: true, rate: 0 })
  })

  it('rests: its socket closed, the frame waiting dropped and those after it closed', () => {
    const { client: c, worker, arrives, paint, pass, drawn, numbers } = client()
    const waiting = arrives(1)
    c.rest()
    expect(worker().posted.at(-1)).toEqual({ kind: 'rest' })
    expect(waiting.closed).toBe(true)
    paint()
    expect(drawn).toEqual([])
    expect(arrives(2).closed).toBe(true)
    pass(5_000)
    expect(numbers().stale).toBe(false)
    c.ask({ width: 400, height: 300 })
    expect(worker().kinds()).toEqual(['open', 'rest'])
    c.resume()
    expect(worker().posted.at(-1)).toEqual({
      kind: 'open',
      url: 'ws://tetera.test/preview/stream',
      state: { width: 400, height: 300 },
    })
    c.ask({ width: 200, height: 100 })
    expect(worker().posted.at(-1)).toEqual({ kind: 'state', state: { width: 200, height: 100 } })
  })

  it('says what the worker refused, until it opens again', () => {
    const { client: c, worker, numbers } = client()
    worker().tell({ kind: 'refused', why: 'not a preview frame' })
    expect(numbers().refused).toBe('not a preview frame')
    c.rest()
    c.resume()
    expect(numbers().refused).toBeUndefined()
  })

  it("stops once the socket's close has gone, or after 1 s, the frames closed", async () => {
    const { client: c, worker, arrives, paint } = client()
    const shown = arrives(1)
    paint()
    const waiting = arrives(2)
    const stopped = c.stop()
    await flushPromises()
    expect(worker().posted.at(-1)).toEqual({ kind: 'close' })
    expect([shown.closed, waiting.closed, worker().terminated]).toEqual([true, true, false])
    const late = arrives(3)
    expect(late.closed).toBe(true)
    worker().tell({ kind: 'closed' })
    await stopped
    expect(worker().terminated).toBe(true)

    const other = client()
    const stopping = other.client.stop()
    other.pass(CLOSE_WAIT - 1)
    await flushPromises()
    expect(other.worker().terminated).toBe(false)
    other.pass(1)
    await stopping
    expect(other.worker().terminated).toBe(true)
  })
})
