// What the live view reads from the server's statistics (P4.05b″): the histogram's heights, linear
// or logarithmic, and its line; the saturated cells as boxes, as the server counts its cells; and
// the profiles' point and values.
import { describe, expect, it } from 'vitest'
import {
  along,
  heights,
  line,
  middle,
  pixelAt,
  saturatedBoxes,
  through,
  type LiveStatistics,
} from './readings'

describe('the histogram', () => {
  it('is scaled to its tallest bin, linear or logarithmic, and flat when empty', () => {
    expect(heights([0, 5, 10, 0], 'linear')).toEqual([0, 0.5, 1, 0])
    const log = heights([0, 9, 99], 'log')
    expect(log.map((h) => h.toFixed(3))).toEqual(['0.000', '0.500', '1.000'])
    // A single count still shows beside many.
    expect(heights([1, 10_000], 'log')[0]).toBeGreaterThan(0.07)
    expect(heights([1, 10_000], 'linear')[0]).toBeLessThan(0.001)
    expect(heights([0, 0], 'linear')).toEqual([0, 0])
    expect(heights([0, 0], 'log')).toEqual([0, 0])
  })

  it('is a line through the middle of each bin’s share, 0 at the bottom', () => {
    expect(line([0, 1, 0.5, 1 / 3], 8, 3)).toBe('1,3 3,0 5,1.5 7,2')
  })
})

describe('the saturated cells', () => {
  it('are boxes in the frame’s pixels, a row’s neighbours one box', () => {
    const mask = [4, 2]
    // Row by row: two cells, then one alone; then the last.
    const saturated = [true, true, false, true, false, false, false, true]
    expect(saturatedBoxes(mask, saturated, { width: 40, height: 20 })).toEqual([
      { x: 0, y: 0, width: 20, height: 10 },
      { x: 30, y: 0, width: 10, height: 10 },
      { x: 30, y: 10, width: 10, height: 10 },
    ])
    expect(saturatedBoxes(mask, Array(8).fill(false), { width: 40, height: 20 })).toEqual([])
  })

  it('hold the pixels the server counts in each cell, where cells don’t divide the frame', () => {
    const [across, down] = [3, 2]
    const frame = { width: 100, height: 7 }
    const saturated = [true, false, true, false, true, false]
    const boxes = saturatedBoxes([across, down], saturated, frame)
    // As the server has it: pixel x in cell ⌊x · across / width⌋.
    for (let y = 0; y < frame.height; y += 1)
      for (let x = 0; x < frame.width; x += 1) {
        const cell =
          Math.floor((y * down) / frame.height) * across + Math.floor((x * across) / frame.width)
        const inside = boxes.some(
          (b) => x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height,
        )
        expect(inside, `${x}, ${y}`).toBe(saturated[cell])
      }
  })
})

describe('the profiles', () => {
  const frame = { width: 96, height: 72 }

  it('run through the frame’s middle, as the server takes it, until a point is picked', () => {
    expect(middle(frame)).toEqual({ x: 48, y: 36 })
    expect(middle({ width: 95, height: 71 })).toEqual({ x: 47, y: 35 })
  })

  it('run through the pixel a point is in, held inside the frame', () => {
    expect(pixelAt({ x: 10.9, y: 3.2 }, frame)).toEqual({ x: 10, y: 3 })
    expect(pixelAt({ x: -4, y: 80 }, frame)).toEqual({ x: 0, y: 71 })
    expect(pixelAt({ x: 96, y: 72 }, frame)).toEqual({ x: 95, y: 71 })
  })

  it('place each value at its 2 × 2 cell’s middle, as a share of the full scale', () => {
    expect(along([0, 2048, 4095, 5000], 4095)).toEqual([
      { at: 1, share: 0 },
      { at: 3, share: 2048 / 4095 },
      { at: 5, share: 1 },
      { at: 7, share: 1 },
    ])
  })

  it('are the statistics’ once they are through the point, for a frame of this size', () => {
    const of = (row: number, column: number, across = 48, down = 36) =>
      ({
        row,
        column,
        row_profile: [Array(across).fill(0), [], []],
        column_profile: [Array(down).fill(0), [], []],
      }) as unknown as LiveStatistics
    expect(through(of(36, 48), { x: 48, y: 36 }, frame)).toBe(true)
    expect(through(of(36, 47), { x: 48, y: 36 }, frame)).toBe(false)
    expect(through(of(35, 48), { x: 48, y: 36 }, frame)).toBe(false)
    // Of a frame binned since, or cut down one way: not this one's.
    expect(through(of(36, 48, 24, 18), { x: 48, y: 36 }, frame)).toBe(false)
    expect(through(of(36, 48, 24, 36), { x: 48, y: 36 }, frame)).toBe(false)
    expect(through(of(36, 48, 48, 18), { x: 48, y: 36 }, frame)).toBe(false)
  })
})
