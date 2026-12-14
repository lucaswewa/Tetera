// A depth map's profile (P4.10c‴): a pixel a step along a line's longer side, each the nearest, so
// its heights are the map's own, its gaps kept; its distance in µm, or pixels; the line across the
// middle to begin with, moved within the map, and drawn by a point over the map's image; its ends
// and their rise; and its chart: runs between the gaps, a sample alone as a dot, round numbers,
// and the sample nearest a point across it.
import { describe, expect, it } from 'vitest'
import {
  chartOf,
  endsOf,
  middleOf,
  movedBy,
  nearestTo,
  pixelAt,
  PLOT,
  profileOf,
  type Profile,
} from './profile'

/** A map of 5 × 4, its height at x, y 10 y + x; a gap at (2, 1). */
const SIDES = [5, 4] as const
const MAP = Float32Array.from({ length: 20 }, (_, i) =>
  i === 7 ? NaN : 10 * Math.floor(i / 5) + (i % 5),
)

const heights = ({ samples }: Profile) => samples.map((s) => s.height)
const pixels = ({ samples }: Profile) => samples.map((s) => [s.x, s.y])

describe('a profile', () => {
  it('is a pixel a step along a row, the map’s own heights, its gap kept', () => {
    const profile = profileOf(MAP, SIDES, [2, 2], { from: [0, 1], to: [4, 1] })
    expect(pixels(profile)).toEqual([
      [0, 1],
      [1, 1],
      [2, 1],
      [3, 1],
      [4, 1],
    ])
    expect(heights(profile)).toEqual([10, 11, NaN, 13, 14])
    // 4 pixels of 2 µm.
    expect(profile.length).toBe(8)
    expect(profile.samples.map((s) => s.along)).toEqual([0, 2, 4, 6, 8])
  })

  it('is a pixel a step along the longer side, each the nearest, either way', () => {
    // 4 across and 1 down: 5 samples, the row changing halfway.
    const down = profileOf(MAP, SIDES, [1, 1], { from: [0, 0], to: [4, 1] })
    expect(pixels(down)).toEqual([
      [0, 0],
      [1, 0],
      [2, 1],
      [3, 1],
      [4, 1],
    ])
    expect(heights(down)).toEqual([0, 1, NaN, 13, 14])
    // Up a column, backwards: 3 down and 0 across.
    const up = profileOf(MAP, SIDES, [1, 1], { from: [3, 3], to: [3, 0] })
    expect(pixels(up)).toEqual([
      [3, 3],
      [3, 2],
      [3, 1],
      [3, 0],
    ])
    expect(heights(up)).toEqual([33, 23, 13, 3])
    // Steeper than across: 1 across and 3 down, the column changing halfway.
    const steep = profileOf(MAP, SIDES, [1, 1], { from: [0, 0], to: [1, 3] })
    expect(pixels(steep)).toEqual([
      [0, 0],
      [0, 1],
      [1, 2],
      [1, 3],
    ])
  })

  it('measures along it in µm, a pixel’s sides apart, or in pixels', () => {
    // 3 across of 0.5 µm, 3 down of 2 µm.
    const profile = profileOf(MAP, SIDES, [0.5, 2], { from: [0, 0], to: [3, 3] })
    expect(profile.length).toBeCloseTo(Math.hypot(1.5, 6), 12)
    expect(profile.samples.at(-1)!.along).toBeCloseTo(profile.length, 12)
    expect(profile.samples[1]!.along).toBeCloseTo(profile.length / 3, 12)
  })

  it('of one pixel is that pixel', () => {
    const profile = profileOf(MAP, SIDES, [1, 1], { from: [4, 3], to: [4, 3] })
    expect(profile.samples).toEqual([{ x: 4, y: 3, along: 0, height: 34 }])
    expect(profile.length).toBe(0)
  })

  it('has its ends, the first and last that are numbers, and the rise between', () => {
    const profile = profileOf(MAP, SIDES, [1, 1], { from: [2, 1], to: [2, 3] })
    // From (2, 1), a gap, to (2, 3).
    expect(endsOf(profile)).toEqual({
      first: profile.samples[1],
      last: profile.samples[2],
      rise: 10,
    })
    const gap = profileOf(MAP, SIDES, [1, 1], { from: [2, 1], to: [2, 1] })
    expect(endsOf(gap)).toBeUndefined()
    // Neither infinity is a height.
    const far = profileOf([Infinity, 1, 2, -Infinity], [4, 1], [1, 1], { from: [0, 0], to: [3, 0] })
    expect(endsOf(far)).toEqual({ first: far.samples[1], last: far.samples[2], rise: 1 })
  })
})

describe('a profile’s line', () => {
  it('is across the middle row to begin with', () => {
    expect(middleOf([5, 4])).toEqual({ from: [0, 2], to: [4, 2] })
    expect(middleOf([1, 1])).toEqual({ from: [0, 0], to: [0, 0] })
  })

  it('is moved as far as the map holds both its ends', () => {
    const line = { from: [1, 1], to: [3, 2] } as const
    expect(movedBy(line, 1, 1, SIDES)).toEqual({ from: [2, 2], to: [4, 3] })
    // Right and down as far as there is room, left and up too.
    expect(movedBy(line, 10, 10, SIDES)).toEqual({ from: [2, 2], to: [4, 3] })
    expect(movedBy(line, -10, -10, SIDES)).toEqual({ from: [0, 0], to: [2, 1] })
    // Drawn the other way, the same.
    const back = { from: [3, 2], to: [1, 1] } as const
    expect(movedBy(back, -10, 10, SIDES)).toEqual({ from: [2, 3], to: [0, 2] })
  })

  it('is drawn at the pixel under a point, the map as large as its box holds, from its top left', () => {
    // 5 × 4 pixels in a box 100 × 40: 10 px a pixel, as the height allows.
    const box = { width: 100, height: 40 }
    expect(pixelAt(0, 0, box, SIDES)).toEqual([0, 0])
    expect(pixelAt(19.9, 10, box, SIDES)).toEqual([1, 1])
    expect(pixelAt(49.9, 39.9, box, SIDES)).toEqual([4, 3])
    // Past the map, on its edge; and before it.
    expect(pixelAt(90, 50, box, SIDES)).toEqual([4, 3])
    expect(pixelAt(-5, -5, box, SIDES)).toEqual([0, 0])
    // In a box 50 × 400: 10 px a pixel, as the width allows.
    expect(pixelAt(25, 25, { width: 50, height: 400 }, SIDES)).toEqual([2, 2])
    // Nowhere in a box of no size.
    expect(pixelAt(0, 0, { width: 0, height: 40 }, SIDES)).toBeUndefined()
  })
})

describe('a profile’s chart', () => {
  it('draws each run between gaps as a path, from the lowest height to the highest', () => {
    // 10, 11, a gap, 13, 14, over 8 µm.
    const chart = chartOf(profileOf(MAP, SIDES, [2, 2], { from: [0, 1], to: [4, 1] }))!
    const width = PLOT.right - PLOT.left
    const x = (along: number) => PLOT.left + (along / 8) * width
    const y = (height: number) => PLOT.bottom - ((height - 10) / 4) * (PLOT.bottom - PLOT.top)
    expect(chart.runs).toEqual([
      `M${x(0)} ${y(10)}L${x(2)} ${y(11)}`,
      `M${x(6)} ${y(13)}L${x(8)} ${y(14)}`,
    ])
    expect(chart.dots).toEqual([])
    expect(chart.at[2]).toEqual({ x: x(4), y: undefined })
    expect(chart.at[4]).toEqual({ x: PLOT.right, y: PLOT.top })
    // Round numbers along it and up it, where they are drawn.
    expect(chart.along.map((t) => t.value)).toEqual([0, 2, 4, 6, 8])
    expect(chart.along[2]).toEqual({ at: x(4), value: 4 })
    expect(chart.up.map((t) => t.value)).toEqual([10, 11, 12, 13, 14])
    expect(chart.up[0]).toEqual({ at: PLOT.bottom, value: 10 })
    // Five steps up it at most: a confidence's from 0.02 to 0.95 in steps of 0.2, not one of 0.5.
    const sure = chartOf(profileOf([0.02, 0.95], [2, 1], [1, 1], { from: [0, 0], to: [1, 0] }))!
    expect(sure.up.map((t) => t.value)).toEqual([0.2, 0.4, 0.6, 0.8])
    // Six steps along it at most: 11 µm in steps of 2, not of 5.
    const row = Float32Array.from({ length: 12 }, (_, i) => i)
    const eleven = chartOf(profileOf(row, [12, 1], [1, 1], { from: [0, 0], to: [11, 0] }))!
    expect(eleven.along.map((t) => t.value)).toEqual([0, 2, 4, 6, 8, 10])
  })

  it('draws a sample alone between gaps as a dot, and a level profile across the middle', () => {
    // 0, a gap, 5, a gap, 6: three alone; and a level row.
    const alone = chartOf(
      profileOf([0, NaN, 5, NaN, 6], [5, 1], [1, 1], { from: [0, 0], to: [4, 0] }),
    )!
    expect(alone.runs).toEqual([])
    expect(alone.dots.map((d) => d.x)).toEqual([
      PLOT.left,
      (PLOT.left + PLOT.right) / 2,
      PLOT.right,
    ])
    const level = chartOf(profileOf([3, 3, 3], [3, 1], [1, 1], { from: [0, 0], to: [2, 0] }))!
    expect(level.runs).toHaveLength(1)
    expect(level.at.map((p) => p.y)).toEqual(Array(3).fill((PLOT.top + PLOT.bottom) / 2))
  })

  it('isn’t drawn across gaps alone; of one sample, it is a dot', () => {
    expect(chartOf(profileOf(MAP, SIDES, [1, 1], { from: [2, 1], to: [2, 1] }))).toBeUndefined()
    const one = chartOf(profileOf(MAP, SIDES, [1, 1], { from: [0, 0], to: [0, 0] }))!
    expect(one.dots).toEqual([{ x: PLOT.left, y: (PLOT.top + PLOT.bottom) / 2 }])
  })

  it('chooses the sample drawn nearest a point across it', () => {
    const width = PLOT.right - PLOT.left
    expect(nearestTo(PLOT.left, 5)).toBe(0)
    expect(nearestTo(PLOT.left + 0.6 * width, 5)).toBe(2)
    expect(nearestTo(PLOT.left + 0.63 * width, 5)).toBe(3)
    expect(nearestTo(PLOT.right, 5)).toBe(4)
    // Before and past the plot, its ends.
    expect(nearestTo(0, 5)).toBe(0)
    expect(nearestTo(10_000, 5)).toBe(4)
    expect(nearestTo(PLOT.right, 1)).toBe(0)
  })
})
