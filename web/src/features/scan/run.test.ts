// A run from what the server tells of it (P4.07b): its tiles taken as it goes from one to the
// next, through a pause and an autofocus; how it ends, with what it made, or why it stopped and
// what is kept; the time left; and how its drawing marks it.
import { describe, expect, it } from 'vitest'
import { planOf, scanJob, stepOf } from '../../../test/scan'
import { begun, ended, filled, isOver, left, told, total, type Run } from './run'

const AREA = { kind: 'snake', x0: 2_000, y0: 2_000, x1: 2_200, y1: 2_060, overlap: 0.1 } as const
const plan = planOf(AREA, [3, 2], 12)
const start = begun('j1', plan)
const at = (index: number) => told(start, stepOf(plan, index))

describe('a run', () => {
  it('waits, with nothing taken, until it is told of', () => {
    expect(start).toMatchObject({ job: 'j1', state: 'queued', plan, taken: 0 })
    expect(isOver(start)).toBe(false)
    expect(total(start)).toBe(6)
    expect(left(start)).toBe(12)
  })

  it('has taken those before the tile it is at, through its autofocus', () => {
    expect(at(0)).toMatchObject({ state: 'running', taken: 0 })
    expect(at(4)).toMatchObject({ state: 'running', taken: 4 })
    const focusing = stepOf(plan, 4, { message: 'tile 5 of 6: autofocus, coarse' })
    expect(told(start, focusing)).toMatchObject({ state: 'running', taken: 4 })
    expect(left(at(3))).toBe(6)
  })

  it('is pausing until it says it holds, and then goes on', () => {
    const pausing = told(start, stepOf(plan, 2, { paused: true }))
    expect(pausing).toMatchObject({ state: 'pausing', taken: 2 })
    const held = told(pausing, stepOf(plan, 3, { paused: true, message: 'paused' }))
    expect(held).toMatchObject({ state: 'paused', taken: 3 })
    expect(isOver(held)).toBe(false)
    expect(told(held, stepOf(plan, 3))).toMatchObject({ state: 'running', taken: 3 })
  })

  it('has taken all of them once the last is written, and none before its first', () => {
    expect(told(at(5), stepOf(plan, null))).toMatchObject({ state: 'running', taken: 6 })
    expect(left(told(at(5), stepOf(plan, null)))).toBe(0)
    expect(told(start, stepOf(plan, null, { done: 0 }))).toMatchObject({ taken: 0 })
  })

  it('without its plan, has none to take and no time left to say', () => {
    const unknown = told(begun('j1'), stepOf(plan, 2))
    expect(unknown).toMatchObject({ state: 'running', taken: 2, plan: undefined })
    expect([total(unknown), left(unknown)]).toEqual([0, 0])
  })
})

describe("a run's end", () => {
  it('is none while its job waits or runs', () => {
    for (const state of ['queued', 'running'] as const) {
      expect(ended(at(2), scanJob({ state }))).toEqual(at(2))
    }
  })

  it('is what it made, its own plan and every tile, once it succeeds', () => {
    const dataset = { id: 'd1', project: 'liver', name: 'Slide 4' }
    const own = planOf(AREA, [2, 2], 8)
    const result = { dataset, plan: own, tiles: [{}, {}, {}, {}], seconds: 7.5 }
    const done = ended(at(2), scanJob({ state: 'succeeded', result }))
    expect(done).toMatchObject({ state: 'succeeded', plan: own, taken: 4 })
    expect(done.made).toEqual({ dataset, seconds: 7.5 })
    expect(isOver(done)).toBe(true)
  })

  it.each(['failed', 'cancelled'] as const)('keeps the tiles taken when it is %s', (state) => {
    const stopped = ended(at(4), scanJob({ state, error: 'the stage is in alarm' }))
    expect(stopped).toMatchObject({ state, taken: 4, error: 'the stage is in alarm' })
    expect(stopped.made).toBeUndefined()
    expect([isOver(stopped), stopped.lost]).toEqual([true, false])
  })

  it('keeps nothing when the service stopped in the middle of it', () => {
    const error = 'interrupted: the service stopped before it ended'
    expect(ended(at(4), scanJob({ state: 'failed', error }))).toMatchObject({ error, lost: true })
  })
})

describe("a run's drawing", () => {
  const stopped = (state: Run['state'], taken = 2) => filled({ ...at(2), state, taken })

  it('marks the next tile until it is over, and the one it failed at', () => {
    for (const state of ['queued', 'running', 'pausing', 'paused'] as const) {
      expect(stopped(state)).toEqual({ taken: 2, mark: 'next' })
    }
    expect(stopped('failed')).toEqual({ taken: 2, mark: 'fault' })
    expect(stopped('cancelled')).toEqual({ taken: 2, mark: undefined })
  })

  it('marks none after the last', () => {
    expect(stopped('running', 6)).toEqual({ taken: 6, mark: undefined })
    expect(stopped('failed', 6)).toEqual({ taken: 6, mark: undefined })
  })
})
