// Calibration's wizard's model (P4.11b): a job's part, each part's last job, a step's state, the
// wizard's place, what a set holds for each part, and an objective's versions.
import { describe, expect, it } from 'vitest'
import { setOf, PIXEL } from '../../../test/calibration'
import { job } from '../../../test/jobs'
import {
  foundOf,
  going,
  lastJobs,
  partOf,
  partsOf,
  placeOf,
  said,
  stateOf,
  versionsOf,
  type Part,
  type Step,
} from './wizard'

const step = (part: string, done = false): Step => ({
  part,
  action: `calibration/${part}`,
  first: '',
  done,
  second_place: false,
})
const steps = (...done: Part[]) =>
  (['dark', 'flat', 'pixel_size', 'colour'] as const).map((part) => step(part, done.includes(part)))

describe("a job's part", () => {
  it('is what a calibration names its job by, and none for another job', () => {
    expect(partOf({ name: 'calibration pixel_size' })).toBe('pixel_size')
    expect(partOf({ name: 'calibration colour' })).toBe('colour')
    expect(partOf({ name: 'calibration' })).toBeUndefined()
    expect(partOf({ name: 'calibration focus' })).toBeUndefined()
    expect(partOf({ name: 'autofocus dark' })).toBeUndefined()
    expect(partOf({ name: 'scan' })).toBeUndefined()
  })

  it('gives each part its newest job, the later of two with the same id', () => {
    const old = job({ name: 'calibration dark', state: 'failed' })
    const newer = job({ name: 'calibration dark', state: 'succeeded' })
    const flat = job({ name: 'calibration flat', state: 'running' })
    const other = job({ name: 'scan' })
    const told = { ...flat, state: 'succeeded' as const }
    const last = lastJobs([newer, old, flat, other, told])
    expect(last.dark).toBe(newer)
    expect(last.flat).toBe(told)
    expect(Object.keys(last)).toEqual(['dark', 'flat'])
  })

  it('goes on while queued or running', () => {
    expect(
      ['queued', 'running', 'succeeded', 'failed', 'cancelled'].map((state) =>
        going(job({ state: state as 'queued' })),
      ),
    ).toEqual([true, true, false, false, false])
    expect(going(undefined)).toBe(false)
  })
})

describe("a step's state", () => {
  it("is its last job's until that succeeds, and then whether the set has its part", () => {
    expect(stateOf(step('dark'), undefined)).toBe('todo')
    expect(stateOf(step('dark', true), undefined)).toBe('done')
    expect(stateOf(step('dark', true), job({ state: 'running' }))).toBe('running')
    expect(stateOf(step('dark'), job({ state: 'queued' }))).toBe('queued')
    expect(stateOf(step('dark', true), job({ state: 'failed' }))).toBe('failed')
    expect(stateOf(step('dark'), job({ state: 'cancelled' }))).toBe('cancelled')
    expect(stateOf(step('dark'), job({ state: 'succeeded' }))).toBe('todo')
    expect(stateOf(step('dark', true), job({ state: 'succeeded' }))).toBe('done')
  })
})

describe("the wizard's place", () => {
  it('is the step whose job goes on, or else the first not done, or none', () => {
    expect(placeOf(steps(), {})).toBe('dark')
    expect(placeOf(steps('dark'), {})).toBe('flat')
    expect(placeOf(steps('dark', 'pixel_size'), {})).toBe('flat')
    const running = job({ name: 'calibration pixel_size', state: 'running' })
    expect(placeOf(steps(), { pixel_size: running })).toBe('pixel_size')
    const queued = job({ name: 'calibration colour', state: 'queued' })
    expect(placeOf(steps('dark', 'flat', 'pixel_size', 'colour'), { colour: queued })).toBe(
      'colour',
    )
    const failed = job({ name: 'calibration dark', state: 'failed' })
    expect(placeOf(steps(), { dark: failed })).toBe('dark')
    expect(placeOf(steps('dark'), { dark: failed })).toBe('flat')
    expect(placeOf(steps('dark', 'flat', 'pixel_size', 'colour'), {})).toBeUndefined()
  })

  it('leaves out a step of a part it doesn’t know', () => {
    expect(placeOf([step('focus'), ...steps('dark')], {})).toBe('flat')
    const running = job({ name: 'calibration flat', state: 'running' })
    expect(placeOf([step('dark')], { flat: running })).toBe('dark')
  })
})

describe('what a set holds', () => {
  it('for each part: the darks, the flat, the pixel and the colours, and who measured them', () => {
    const set = setOf('20x', 3, ['dark', 'flat', 'pixel_size', 'colour'], '2026-12-14T10:03:00Z')
    set.darks[1] = {
      ...set.darks[1]!,
      measured: { at: '2026-12-14T11:00:00Z', version: 4, report: null },
    }
    expect(foundOf(set, 'dark')).toEqual({
      part: 'dark',
      darks: 2,
      version: 4,
      at: '2026-12-14T11:00:00Z',
    })
    expect(foundOf(set, 'flat')).toEqual({ part: 'flat', version: 3, at: '2026-12-14T10:03:00Z' })
    expect(foundOf(set, 'pixel_size')).toEqual({
      part: 'pixel_size',
      pixel: PIXEL,
      angle: 0.6,
      version: 3,
      at: '2026-12-14T10:03:00Z',
    })
    expect(foundOf(set, 'colour')).toEqual({
      part: 'colour',
      gains: [1.42, 1, 1.51],
      error: 2.37,
      version: 3,
      at: '2026-12-14T10:03:00Z',
    })
    expect(partsOf(set)).toEqual(['dark', 'flat', 'pixel_size', 'colour'])
  })

  it('nothing it lacks, nor with no set', () => {
    const set = setOf('20x', 1, ['flat'])
    expect(['dark', 'pixel_size', 'colour'].map((part) => foundOf(set, part as Part))).toEqual([
      undefined,
      undefined,
      undefined,
    ])
    expect(partsOf(set)).toEqual(['flat'])
    expect(partsOf(setOf('20x', 1, []))).toEqual([])
    expect(foundOf(null, 'dark')).toBeUndefined()
    expect(foundOf(undefined, 'flat')).toBeUndefined()
  })
})

describe("an objective's versions", () => {
  it('are its own, the newest first', () => {
    const sets = [
      setOf('20x', 1, []),
      setOf('10x', 2, []),
      setOf('20x', 3, []),
      setOf('20x', 2, []),
    ]
    expect(versionsOf(sets, '20x').map((set) => set.version)).toEqual([3, 2, 1])
    expect(versionsOf(sets, '10x').map((set) => set.version)).toEqual([2])
    expect(versionsOf(sets, '50x')).toEqual([])
  })
})

it('says what an error says', () => {
  expect(said(new Error('no objective'))).toBe('no objective')
  expect(said('plain')).toBe('plain')
})
