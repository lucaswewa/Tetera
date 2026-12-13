// P4.10a: the shapes' model: the shoelace formula, either way round; lengths; µm from the pixel;
// a point in each shape; the same figures as the server's measure for the same shapes.
import { describe, expect, it } from 'vitest'
import { area, inside, length, measures, outline, type Place, type Point } from './shapes'

const box: Place = { shape: 'box', x: 2, y: 1, width: 3, height: 2 }
const triangle: Place = {
  shape: 'polygon',
  points: [
    [0, 0],
    [8, 0],
    [0, 6],
  ],
}
const ell: Point[] = [
  [0, 0],
  [4, 0],
  [4, 1],
  [1, 1],
  [1, 3],
  [0, 3],
]

describe('the shoelace formula', () => {
  it('is the same either way round', () => {
    expect(area(ell)).toBe(6)
    expect(area([...ell].reverse())).toBe(6)
    expect(
      area([
        [0, 0],
        [0, 6],
        [8, 0],
      ]),
    ).toBe(24)
    expect(
      area([
        [0, 0],
        [8, 0],
        [0, 6],
      ]),
    ).toBe(24)
  })

  it('is nothing for fewer than three points', () => {
    expect(area([])).toBe(0)
    expect(
      area([
        [1, 1],
        [5, 5],
      ]),
    ).toBe(0)
  })
})

describe('a shape’s outline and length', () => {
  it('closes a box and a polygon, not a line', () => {
    expect(outline(box)).toEqual({
      points: [
        [2, 1],
        [5, 1],
        [5, 3],
        [2, 3],
      ],
      closed: true,
    })
    expect(length(outline(box).points, true)).toBe(10)
    expect(
      length(
        [
          [0, 0],
          [3, 4],
          [3, 0],
        ],
        false,
      ),
    ).toBe(9)
    expect(
      length(
        [
          [0, 0],
          [3, 4],
          [3, 0],
        ],
        true,
      ),
    ).toBe(12)
    expect(length([[1, 1]], true)).toBe(0)
    expect(length([], true)).toBe(0)
  })
})

describe('a point’s outline', () => {
  it('is its place, open', () => {
    expect(outline({ shape: 'point', x: 3, y: 2 })).toEqual({ points: [[3, 2]], closed: false })
  })
})

describe('a shape’s measures', () => {
  it('are a box’s, right to a pixel, in µm from the pixel', () => {
    expect(measures(box, 0.5)).toEqual({ lengthPx: 10, lengthUm: 5, areaPx: 6, areaUm2: 1.5 })
  })

  it('are a polygon’s either way round', () => {
    const back: Place = {
      shape: 'polygon',
      points: [
        [0, 0],
        [0, 6],
        [8, 0],
      ],
    }
    const expected = { lengthPx: 24, lengthUm: 48, areaPx: 24, areaUm2: 96 }
    expect(measures(triangle, 2)).toEqual(expected)
    expect(measures(back, 2)).toEqual(expected)
  })

  it('are a line’s length, and nothing of a point’s', () => {
    const line: Place = {
      shape: 'line',
      points: [
        [0.5, 2.5],
        [5.5, 2.5],
        [5.5, 4.5],
      ],
    }
    expect(measures(line, 0.25)).toEqual({
      lengthPx: 7,
      lengthUm: 1.75,
      areaPx: null,
      areaUm2: null,
    })
    const point: Place = { shape: 'point', x: 3, y: 2 }
    expect(measures(point, 0.5)).toEqual({
      lengthPx: null,
      lengthUm: null,
      areaPx: null,
      areaUm2: null,
    })
  })
})

describe('a point in a shape', () => {
  it('is in a box or a polygon, by the same points the server counts', () => {
    const points: Point[] = [
      [2.5, 1.5],
      [4.9, 2.9],
      [5.1, 2],
      [9, 7],
      [3, 2],
    ]
    expect(points.filter((p) => inside(box, p))).toEqual([
      [2.5, 1.5],
      [4.9, 2.9],
      [3, 2],
    ])
    expect(points.filter((p) => inside(triangle, p))).toEqual([
      [2.5, 1.5],
      [5.1, 2],
      [3, 2],
    ])
  })

  it('is in a concave polygon’s arms, not its hollow', () => {
    const l: Place = { shape: 'polygon', points: ell.map(([x, y]) => [x, y]) }
    expect(inside(l, [3.5, 0.5])).toBe(true)
    expect(inside(l, [0.5, 2.5])).toBe(true)
    expect(inside(l, [2.5, 2.5])).toBe(false)
  })

  it('is not in a box to its left, whose ray crosses two edges', () => {
    expect(inside(box, [-1, 2])).toBe(false)
    expect(inside(box, [1.9, 1.5])).toBe(false)
  })

  it('is in a box on its top and left edges, not its bottom and right, as a pixel is', () => {
    expect(inside(box, [3, 1])).toBe(true)
    expect(inside(box, [2, 2])).toBe(true)
    expect(inside(box, [3, 3])).toBe(false)
    expect(inside(box, [5, 2])).toBe(false)
  })

  it('is never in a point or a line', () => {
    expect(inside({ shape: 'point', x: 1, y: 1 }, [1, 1])).toBe(false)
    expect(
      inside(
        {
          shape: 'line',
          points: [
            [0, 0],
            [4, 4],
            [0, 4],
          ],
        },
        [1, 3],
      ),
    ).toBe(false)
  })
})
