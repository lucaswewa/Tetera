// The camera panel's fields from the capabilities (P4.06a): the modes with their sizes and rates
// at the depth chosen, the depths a mode offers, the binnings and triggers each once and the
// plainest first, the ranges, and a number field's step.
import { describe, expect, it } from 'vitest'
import { CAPABILITIES } from '../../../test/camera'
import {
  figures,
  binningValue,
  binnings,
  depths,
  exposures,
  fps,
  gains,
  modes,
  readBinning,
  stepFor,
  triggers,
  type Capabilities,
} from './fields'

const caps = CAPABILITIES as Capabilities

describe('the modes', () => {
  it('are the camera’s, in its order, each with its size and its fastest rate at the depth', () => {
    expect(modes(caps, 8)).toEqual([
      { value: '0', parts: { name: 'full', width: 912, height: 608, fps: 14.49 } },
      { value: '1', parts: { name: 'binned 2 × 2', width: 456, height: 304, fps: 53.14 } },
      { value: '2', parts: { name: 'binned 3 × 3', width: 304, height: 202, fps: 67.26 } },
    ])
    expect(modes(caps, 12).map((m) => m.parts.fps)).toEqual([7.24, 26.57, 33.87])
  })

  it('run at their 8-bit rate at 8 bits, and in 16-bit words above', () => {
    const mode = caps.modes[0]!
    expect([fps(mode, 8), fps(mode, 12), fps(mode, 16)]).toEqual([14.49, 7.24, 7.24])
  })
})

describe('the depths', () => {
  it('are the mode’s, deepest first', () => {
    expect(depths(caps, 1)).toEqual([
      { value: '12', parts: { bits: 12 } },
      { value: '8', parts: { bits: 8 } },
    ])
  })

  it('are none for a mode the camera hasn’t', () => {
    expect(depths(caps, 9)).toEqual([])
  })
})

describe('the binnings', () => {
  it('are none alone for a camera that offers none', () => {
    expect(binnings(caps)).toEqual([{ value: '1x1', parts: { x: 1, y: 1 } }])
  })

  it('put none first, and list each once, in the camera’s order', () => {
    const offered = {
      ...caps,
      binnings: [
        { x: 2, y: 2 },
        { x: 1, y: 1 },
        { x: 4, y: 2 },
        { x: 2, y: 2 },
      ],
    }
    expect(binnings(offered).map((b) => b.value)).toEqual(['1x1', '2x2', '4x2'])
  })

  it('are written and read back as a chooser’s values', () => {
    for (const b of [
      { x: 1, y: 1 },
      { x: 3, y: 2 },
    ])
      expect(readBinning(binningValue(b))).toEqual(b)
    for (const wrong of ['', '2', '2x', 'x2', '0x1', '2 x 2', '-1x1'])
      expect(readBinning(wrong), wrong).toBeUndefined()
  })
})

describe('the triggers', () => {
  it('put free-running first, once', () => {
    const offered = {
      ...caps,
      triggers: ['software', 'free_run', 'external'] as Capabilities['triggers'],
    }
    expect(triggers(offered).map((t) => t.value)).toEqual(['free_run', 'software', 'external'])
    expect(triggers({ ...caps, triggers: [] }).map((t) => t.value)).toEqual(['free_run'])
  })
})

describe('the numbers', () => {
  it('take the camera’s ranges', () => {
    expect(exposures(caps)).toEqual({ min: 0.1, max: 10_000 })
    expect(gains(caps)).toEqual({ min: 1, max: 16 })
  })

  it('step by a tenth of the value’s order, at least 0.01', () => {
    expect([10, 25, 100, 1_500, 1, 0.5, 0.1, 0.012].map(stepFor)).toEqual([
      1, 1, 10, 100, 0.1, 0.01, 0.01, 0.01,
    ])
    expect([0, -1, Number.NaN].map(stepFor)).toEqual([1, 1, 1])
  })

  it('show a range’s ends to four figures, without a float’s noise (P5.03c″)', () => {
    expect([0.07550000083938357, 4398.126720428467, 0, 240, 10_000, 0.1].map(figures)).toEqual([
      0.0755, 4398, 0, 240, 10_000, 0.1,
    ])
  })
})
