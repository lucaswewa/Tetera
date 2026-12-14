// How a volume is seen (P4.10c): the colour maps over its range, the opacity ramp over it either
// way, a colour volume's darkness, and the range of its samples that are numbers.
import { describe, expect, it } from 'vitest'
import {
  CLEAR,
  colours,
  DENSE,
  DENSE_FROM,
  firstRamp,
  PRESETS,
  rangeOf,
  ramp,
  SEEN,
  STOPS,
  withDarkness,
} from './presets'

describe('how a volume is seen', () => {
  it('has three presets, each from the least of the range to its most', () => {
    expect(PRESETS).toEqual(['grey', 'hot', 'coolWarm'])
    for (const preset of PRESETS) {
      const stops = STOPS[preset]
      expect(stops[0]![0]).toBe(0)
      expect(stops.at(-1)![0]).toBe(1)
    }
    expect(SEEN).toEqual({ preset: 'grey', clear: 0.5, dense: 0.99 })
    expect([CLEAR, DENSE_FROM]).toEqual([0.5, 0.99])
  })

  it('spreads a colour map over the range', () => {
    expect(colours('grey', [100, 300])).toEqual([
      [100, 0, 0, 0],
      [300, 1, 1, 1],
    ])
    expect(colours('coolWarm', [0, 2]).map(([at]) => at)).toEqual([0, 1, 2])
  })

  it('ramps the opacity from clear to dense over the range', () => {
    expect(ramp({ preset: 'grey', clear: 0.25, dense: 0.75 }, [0, 200])).toEqual([
      [50, 0],
      [150, DENSE],
    ])
    expect(DENSE).toBeLessThan(1)
  })

  it('ramps it the other way when dense comes first: dense up to there, clear from', () => {
    expect(ramp({ preset: 'grey', clear: 0.75, dense: 0.25 }, [0, 200])).toEqual([
      [50, DENSE],
      [150, 0],
    ])
  })

  it('keeps the ends apart when they meet, or the range is one value', () => {
    expect(ramp({ preset: 'grey', clear: 0.5, dense: 0.5 }, [0, 1000])).toEqual([
      [500, 0],
      [501, DENSE],
    ])
    expect(ramp({ preset: 'grey', clear: 0, dense: 1 }, [7, 7])).toEqual([
      [7, 0],
      [8, DENSE],
    ])
  })

  it("gives a colour volume's voxels their darkness as a fourth", () => {
    const rgb = Uint8Array.from([255, 255, 255, 0, 0, 0, 255, 0, 0, 10, 200, 30])
    expect([...withDarkness(rgb)]).toEqual([
      255,
      255,
      255,
      0,
      0,
      0,
      0,
      255,
      255,
      0,
      0,
      255 - 54,
      10,
      200,
      30,
      255 - Math.round(0.2126 * 10 + 0.7152 * 200 + 0.0722 * 30),
    ])
  })

  it('starts its ramp where half its voxels are clear, and the top hundredth dense', () => {
    const even = Uint16Array.from({ length: 1_000 }, (_, k) => 1_000 + k)
    expect(firstRamp(even, 1)).toEqual({ range: [1_000, 1_999], clear: 0.5, dense: 0.99 })
    // Most of them low: the ramp starts low, and is dense from the few high.
    const low = Float32Array.from({ length: 1_000 }, (_, k) => (k < 990 ? k / 990 : 100 + k))
    const { clear, dense } = firstRamp(low, 1)
    expect(clear).toBeCloseTo(0.001, 3)
    expect(dense).toBeLessThan(0.01)
    // Those that aren't numbers left out.
    const gaps = Float32Array.from([NaN, ...even, NaN])
    expect(firstRamp(gaps, 1)).toEqual(firstRamp(even, 1))
    expect(firstRamp(Float32Array.from([NaN]), 1)).toEqual({
      range: [0, 1],
      clear: SEEN.clear,
      dense: SEEN.dense,
    })
  })

  it("starts a colour volume's ramp over its darkness, from 0 to 255", () => {
    const white = new Uint8Array(30).fill(255)
    expect(firstRamp(white, 3)).toEqual({ range: [0, 255], clear: 0.001, dense: 0.001 })
    // Half white, half black: clear from the white, dense only at the black.
    const half = Uint8Array.from({ length: 60 }, (_, k) => (k < 30 ? 255 : 0))
    expect(firstRamp(half, 3)).toEqual({ range: [0, 255], clear: 0.001, dense: 1 })
  })

  it('finds the range of the samples that are numbers', () => {
    expect(rangeOf(Uint16Array.from([300, 7, 4000, 12]))).toEqual([7, 4000])
    expect(rangeOf(Float32Array.from([NaN, 0.5, Infinity, -0.25, NaN]))).toEqual([-0.25, 0.5])
    expect(rangeOf(Float32Array.from([NaN, NaN]))).toEqual([0, 1])
    expect(rangeOf(new Uint8Array(0))).toEqual([0, 1])
    expect(rangeOf(Uint8Array.from([9, 9, 9]))).toEqual([9, 10])
  })
})
