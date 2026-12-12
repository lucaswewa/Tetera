// The scan's plan (P4.07a): asked 300 ms after the last change, or at once; only the latest's
// answer kept, the one before it given up; not asked while a
// field is refused, nor before the stage's place is known; and stopped.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { planOf, scanWorld } from '../../../test/scan'
import { STAGE, START } from '../../../test/stage'
import type { Capabilities } from '../../api/stage'
import { place } from './form'
import { AFTER, useScan } from './store'

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

/** The store over a server by hand, its form placed. */
function store() {
  const world = scanWorld()
  let scan!: ReturnType<typeof useScan>
  mount(
    {
      setup() {
        scan = useScan()
        return () => null
      },
    },
    { global: { plugins: [createPinia()], provide: world.provide } },
  )
  const put = () => place(scan.form, START, STAGE as Capabilities)
  return { ...world, scan, put }
}
/** How many tiles the plan has, or why it was refused. */
const answered = (scan: ReturnType<typeof useScan>) => {
  const answer = scan.answer
  if (answer === undefined) return undefined
  return 'plan' in answer ? answer.plan.positions.length : answer.refused
}

describe("the scan's plan", () => {
  it("isn't asked before the stage's place is known", async () => {
    const { scan, planned, put } = store()
    expect(scan.state).toBe('waiting')
    void scan.ask()
    scan.askSoon()
    await vi.advanceTimersByTimeAsync(10 * AFTER)
    expect([scan.state, planned]).toEqual(['waiting', []])
    put()
    void scan.ask()
    await flushPromises()
    expect([scan.state, answered(scan), planned.length]).toEqual(['planned', 1, 1])
  })

  it('is asked once, 300 ms after the last of a burst of changes', async () => {
    const { scan, planned, put } = store()
    put()
    for (const settle of [10, 20, 30]) {
      scan.form.settle = settle
      scan.askSoon()
      expect(scan.state).toBe('asking')
      await vi.advanceTimersByTimeAsync(AFTER - 1)
    }
    expect(planned).toEqual([])
    await vi.advanceTimersByTimeAsync(1)
    expect(planned.map((p) => p.settle_ms)).toEqual([30])
    expect(scan.state).toBe('planned')
  })

  it("keeps the last answer while another is asked, and only the latest's once it comes", async () => {
    const { scan, world, planned, signals, put, release } = store()
    put()
    void scan.ask()
    await flushPromises()
    expect(answered(scan)).toBe(1)
    world.plan = (request) => planOf(request.pattern, [request.settle_ms ?? 0, 1], 9)
    world.holding = true
    for (const settle of [2, 3]) {
      scan.form.settle = settle
      void scan.ask()
      await flushPromises()
    }
    expect([scan.state, answered(scan), planned.length]).toEqual(['asking', 1, 3])
    // The earlier one is given up, not left to run.
    expect(signals.map((signal) => signal.aborted)).toEqual([false, true, false])
    // The earlier one's answer comes last.
    release(1)
    await flushPromises()
    expect([scan.state, answered(scan)]).toEqual(['planned', 3])
    release(0)
    await flushPromises()
    expect([scan.state, answered(scan)]).toEqual(['planned', 3])
  })

  it("lets an earlier one's answer be that comes first", async () => {
    const { scan, world, put, release } = store()
    put()
    world.plan = (request) => planOf(request.pattern, [request.settle_ms ?? 0, 1], 9)
    world.holding = true
    for (const settle of [2, 3]) {
      scan.form.settle = settle
      void scan.ask()
      await flushPromises()
    }
    release(0)
    await flushPromises()
    expect([scan.state, answered(scan)]).toEqual(['asking', undefined])
    release(1)
    await flushPromises()
    expect([scan.state, answered(scan)]).toEqual(['planned', 3])
  })

  it("says why the server refused it, in its words, and a later plan takes the refusal's place", async () => {
    const { scan, world, put } = store()
    put()
    world.plan = () => 'invalid_argument: a scan needs an objective fitted'
    void scan.ask()
    await flushPromises()
    expect(scan.state).toBe('refused')
    expect(answered(scan)).toBe('invalid_argument: a scan needs an objective fitted')
    world.plan = (request) => planOf(request.pattern, [2, 2], 9)
    void scan.ask()
    await flushPromises()
    expect([scan.state, answered(scan)]).toEqual(['planned', 4])
  })

  it("isn't asked while a field is refused, and what was on its way is dropped", async () => {
    const { scan, world, planned, put, release } = store()
    put()
    world.holding = true
    void scan.ask()
    await flushPromises()
    scan.unsettled.add('overlap')
    scan.askSoon()
    expect(scan.state).toBe('unsettled')
    release(0)
    await vi.advanceTimersByTimeAsync(10 * AFTER)
    void scan.ask()
    await flushPromises()
    expect([planned.length, answered(scan)]).toEqual([1, undefined])
    scan.unsettled.delete('overlap')
    expect(scan.state).toBe('waiting')
  })

  it('stopped, asks no more: neither what waited, nor what was on its way', async () => {
    const { scan, world, planned, put, release } = store()
    put()
    scan.askSoon()
    scan.stop()
    await vi.advanceTimersByTimeAsync(10 * AFTER)
    expect([scan.state, planned]).toEqual(['waiting', []])
    world.holding = true
    void scan.ask()
    await flushPromises()
    scan.stop()
    release(0)
    await flushPromises()
    expect([scan.state, answered(scan)]).toEqual(['waiting', undefined])
  })
})
