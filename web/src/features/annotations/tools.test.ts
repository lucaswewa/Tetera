// The tools' model (P4.10a′): the page's points to the frame's and back at several zooms; the
// shape each tool makes of its points, and those that make none; and a shape moved, a vertex of
// it moved, each kept within its frame.
import { describe, expect, it } from 'vitest'
import type { Place } from './shapes'
import {
  apart,
  bounds,
  made,
  moved,
  toFrame,
  toScreen,
  TOOLS,
  vertices,
  withVertex,
  within,
} from './tools'

const SIZE = { width: 200, height: 100 }
const BOX: Place = { shape: 'box', x: 10, y: 20, width: 30, height: 40 }
const TRIANGLE: Place = {
  shape: 'polygon',
  points: [
    [10, 10],
    [50, 10],
    [10, 40],
  ],
}

describe('the page and the frame', () => {
  it.each([0.25, 1, 4])('go between at a zoom of %s', (scale) => {
    const view = { x: -30, y: 12, scale }
    expect(toFrame(view, [-30, 12])).toEqual([0, 0])
    expect(toFrame(view, [-30 + 10 * scale, 12 + 5 * scale])).toEqual([10, 5])
    expect(toScreen(view, [10, 5])).toEqual([-30 + 10 * scale, 12 + 5 * scale])
    expect(toFrame(view, toScreen(view, [7.5, 3.25]))).toEqual([7.5, 3.25])
  })

  it('keep a point within the frame', () => {
    expect(within([-5, 50], SIZE)).toEqual([0, 50])
    expect(within([250, -1], SIZE)).toEqual([200, 0])
    expect(within([20, 130], SIZE)).toEqual([20, 100])
    expect(within([200, 100], SIZE)).toEqual([200, 100])
  })

  it('measure how far apart two points are', () => {
    expect(apart([1, 1], [4, 5])).toBe(5)
  })
})

describe('the shapes the tools make', () => {
  it('offer choosing first, then each kind', () => {
    expect(TOOLS).toEqual(['select', 'point', 'line', 'polygon', 'box'])
  })

  it('make a point of one', () => {
    expect(made('point', [[3, 4]])).toEqual({ shape: 'point', x: 3, y: 4 })
    expect(made('point', [])).toBeUndefined()
  })

  it('make a line of two that differ', () => {
    expect(
      made('line', [
        [1, 2],
        [5, 2],
      ]),
    ).toEqual({
      shape: 'line',
      points: [
        [1, 2],
        [5, 2],
      ],
    })
    expect(
      made('line', [
        [1, 2],
        [1, 2],
      ]),
    ).toBeUndefined()
    expect(made('line', [[1, 2]])).toBeUndefined()
  })

  it('make a box of two opposite corners, either way round', () => {
    const box = { shape: 'box', x: 10, y: 20, width: 30, height: 40 }
    expect(
      made('box', [
        [10, 20],
        [40, 60],
      ]),
    ).toEqual(box)
    expect(
      made('box', [
        [40, 60],
        [10, 20],
      ]),
    ).toEqual(box)
    expect(
      made('box', [
        [40, 20],
        [10, 60],
      ]),
    ).toEqual(box)
  })

  it('make no box without a width or a height', () => {
    expect(
      made('box', [
        [10, 20],
        [10, 60],
      ]),
    ).toBeUndefined()
    expect(
      made('box', [
        [10, 20],
        [40, 20],
      ]),
    ).toBeUndefined()
    expect(made('box', [[10, 20]])).toBeUndefined()
  })

  it('make a polygon of three or more with an area', () => {
    const points: [number, number][] = [
      [0, 0],
      [4, 0],
      [0, 3],
    ]
    expect(made('polygon', points)).toEqual({ shape: 'polygon', points })
    expect(made('polygon', points.slice(0, 2))).toBeUndefined()
    expect(
      made('polygon', [
        [0, 0],
        [2, 2],
        [4, 4],
      ]),
    ).toBeUndefined()
  })

  it('copy the points they are given', () => {
    const points: [number, number][] = [
      [0, 0],
      [4, 0],
      [0, 3],
    ]
    const place = made('polygon', points)!
    points[0]![0] = 9
    expect(place).toMatchObject({
      points: [
        [0, 0],
        [4, 0],
        [0, 3],
      ],
    })
  })
})

describe('a shape moved', () => {
  it('has its handles at its points, a box at its corners from the top left, clockwise', () => {
    expect(vertices(BOX)).toEqual([
      [10, 20],
      [40, 20],
      [40, 60],
      [10, 60],
    ])
    expect(vertices({ shape: 'point', x: 1, y: 2 })).toEqual([[1, 2]])
    expect(bounds(TRIANGLE)).toEqual({ left: 10, top: 10, right: 50, bottom: 40 })
  })

  it('goes as far as it is moved', () => {
    expect(moved(BOX, [5, -3], SIZE)).toEqual({ ...BOX, x: 15, y: 17 })
    expect(moved({ shape: 'point', x: 1, y: 2 }, [1, 1], SIZE)).toEqual({
      shape: 'point',
      x: 2,
      y: 3,
    })
    expect(moved(TRIANGLE, [1, 2], SIZE)).toEqual({
      shape: 'polygon',
      points: [
        [11, 12],
        [51, 12],
        [11, 42],
      ],
    })
  })

  it('stops at each side of the frame, the whole of it within', () => {
    expect(moved(BOX, [-50, 0], SIZE)).toMatchObject({ x: 0, y: 20 })
    expect(moved(BOX, [500, 0], SIZE)).toMatchObject({ x: 170, y: 20 })
    expect(moved(BOX, [0, -50], SIZE)).toMatchObject({ x: 10, y: 0 })
    expect(moved(BOX, [0, 500], SIZE)).toMatchObject({ x: 10, y: 60 })
    expect(moved(TRIANGLE, [500, 500], SIZE)).toEqual({
      shape: 'polygon',
      points: [
        [160, 70],
        [200, 70],
        [160, 100],
      ],
    })
  })

  it('moves a line by its points', () => {
    const line: Place = {
      shape: 'line',
      points: [
        [0, 0],
        [10, 10],
      ],
    }
    expect(moved(line, [-1, 3], SIZE)).toEqual({
      shape: 'line',
      points: [
        [0, 3],
        [10, 13],
      ],
    })
  })
})

describe('a vertex moved', () => {
  it('moves a point', () => {
    expect(withVertex({ shape: 'point', x: 1, y: 2 }, 0, [5, 6])).toEqual({
      shape: 'point',
      x: 5,
      y: 6,
    })
  })

  it('moves a box’s corner, the one opposite kept', () => {
    // The bottom right corner, out.
    expect(withVertex(BOX, 2, [60, 70])).toEqual({ ...BOX, width: 50, height: 50 })
    // The top left, in.
    expect(withVertex(BOX, 0, [20, 30])).toEqual({
      shape: 'box',
      x: 20,
      y: 30,
      width: 20,
      height: 30,
    })
    // The top right, past the left side: the box turns over.
    expect(withVertex(BOX, 1, [0, 10])).toEqual({
      shape: 'box',
      x: 0,
      y: 10,
      width: 10,
      height: 50,
    })
    // The bottom left.
    expect(withVertex(BOX, 3, [5, 65])).toEqual({
      shape: 'box',
      x: 5,
      y: 20,
      width: 35,
      height: 45,
    })
  })

  it('leaves a box as it was rather than empty', () => {
    expect(withVertex(BOX, 2, [10, 70])).toEqual(BOX)
  })

  it('moves one of a line’s or a polygon’s points', () => {
    expect(withVertex(TRIANGLE, 1, [60, 20])).toEqual({
      shape: 'polygon',
      points: [
        [10, 10],
        [60, 20],
        [10, 40],
      ],
    })
    const line: Place = {
      shape: 'line',
      points: [
        [0, 0],
        [10, 10],
      ],
    }
    expect(withVertex(line, 0, [3, 4])).toEqual({
      shape: 'line',
      points: [
        [3, 4],
        [10, 10],
      ],
    })
  })

  it('leaves a line or a polygon as it was rather than no shape', () => {
    const line: Place = {
      shape: 'line',
      points: [
        [0, 0],
        [10, 10],
      ],
    }
    expect(withVertex(line, 0, [10, 10])).toEqual(line)
    expect(withVertex(TRIANGLE, 2, [30, 10])).toEqual(TRIANGLE)
  })
})
