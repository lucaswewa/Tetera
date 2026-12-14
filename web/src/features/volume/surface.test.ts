// A depth map's mesh (P4.10c″): two triangles a square, its points where the pixels are and its
// heights the map's; a square with a corner that isn't a number left out, its points at the lowest
// height so the bounds are the heights'; every n-th pixel's for a large map, the last kept; the
// exaggeration it is first shown at; and the map as an image, its gaps clear.
import { describe, expect, it } from 'vitest'
import { colours } from './presets'
import {
  exaggerationFor,
  gapsOf,
  mapPixelsOf,
  meshOf,
  MOST_EXAGGERATION,
  spreadOf,
  strideOf,
  takenOf,
} from './surface'

/** The mesh's triangles, each its three points. */
function triangles(polys: Uint32Array): number[][] {
  const all: number[][] = []
  for (let k = 0; k < polys.length; k += 4) {
    expect(polys[k]).toBe(3)
    all.push([...polys.subarray(k + 1, k + 4)])
  }
  return all
}

/** The mesh's points, x, y and z each. */
const pointsOf = (points: Float32Array) =>
  Array.from({ length: points.length / 3 }, (_, k) => [...points.subarray(k * 3, k * 3 + 3)])

describe('a mesh', () => {
  it('is two triangles a square, at the pixels, µm, its heights the map’s', () => {
    // 3 × 2 pixels, 0.5 µm across and 2 down.
    const heights = [10, 11, 12, 13, 14, 15.5]
    const mesh = meshOf(heights, [3, 2], [0.5, 2])
    expect(pointsOf(mesh.points)).toEqual([
      [0, 0, 10],
      [0.5, 0, 11],
      [1, 0, 12],
      [0, 2, 13],
      [0.5, 2, 14],
      [1, 2, 15.5],
    ])
    expect([...mesh.values]).toEqual(heights)
    // Each square's two, corner a, then b to its right, c below b, and d below a.
    expect(triangles(mesh.polys)).toEqual([
      [0, 1, 4],
      [0, 4, 3],
      [1, 2, 5],
      [1, 5, 4],
    ])
    expect(mesh).toMatchObject({ squares: 2, gaps: 0, stride: 1 })
  })

  it('leaves out each square with a corner that isn’t a number, its point at the lowest', () => {
    // 4 × 3; the pixel at (1, 1) unclear: the four squares around it go, the two others stay.
    const heights = [5, 6, 7, 8, 9, NaN, 4, 3, 2, 1, 0.5, 9]
    const mesh = meshOf(heights, [4, 3], [1, 1])
    expect(mesh).toMatchObject({ squares: 2, gaps: 4 })
    // Only (2, 0)–(3, 1) and (2, 1)–(3, 2) are left.
    expect(triangles(mesh.polys)).toEqual([
      [2, 3, 7],
      [2, 7, 6],
      [6, 7, 11],
      [6, 11, 10],
    ])
    expect(triangles(mesh.polys).flat()).not.toContain(5)
    // Its point, held by none, is at the lowest height, so the bounds are the heights'.
    expect(pointsOf(mesh.points)[5]).toEqual([1, 1, 0.5])
    expect(mesh.values[5]).toBe(0.5)
    expect(mesh.values.every(Number.isFinite)).toBe(true)
  })

  it('takes neither infinity as the lowest', () => {
    const mesh = meshOf([-Infinity, 2, 3, NaN], [2, 2], [1, 1])
    expect(mesh.squares).toBe(0)
    expect([...mesh.values]).toEqual([2, 2, 3, 2])
  })

  it('of a map with no heights at all has no squares, its points at 0', () => {
    const mesh = meshOf([NaN, NaN, NaN, NaN], [2, 2], [1, 1])
    expect(mesh).toMatchObject({ squares: 0, gaps: 1 })
    expect([...mesh.values]).toEqual([0, 0, 0, 0])
  })

  it('takes every n-th pixel of a large map, the last kept, at most so many squares a side', () => {
    expect(strideOf([513, 100])).toBe(1)
    expect(strideOf([514, 100])).toBe(2)
    expect(strideOf([100, 5472])).toBe(11)
    expect(strideOf([1, 1])).toBe(1)
    expect(takenOf(7, 3)).toEqual([0, 3, 6])
    expect(takenOf(8, 3)).toEqual([0, 3, 6, 7])
    expect(takenOf(1, 3)).toEqual([0])
    // 7 × 5 at most 3 squares a side: every 2nd pixel, x 0, 2, 4, 6 and y 0, 2, 4.
    const heights = Array.from({ length: 35 }, (_, i) => i)
    const mesh = meshOf(heights, [7, 5], [1, 1], 3)
    expect(mesh.stride).toBe(2)
    expect(pointsOf(mesh.points).map(([x, y, z]) => [x, y, z])).toEqual(
      [0, 2, 4].flatMap((y) => [0, 2, 4, 6].map((x) => [x, y, y * 7 + x])),
    )
    expect(mesh).toMatchObject({ squares: 6, gaps: 0 })
    // A gap between the pixels taken isn't seen; one at a pixel taken is.
    const gapped = [...heights]
    gapped[1] = NaN
    expect(meshOf(gapped, [7, 5], [1, 1], 3).gaps).toBe(0)
    gapped[2] = NaN
    expect(meshOf(gapped, [7, 5], [1, 1], 3).gaps).toBe(2)
  })
})

describe('where the heights mostly lie', () => {
  it('is from their hundredth to their ninety-ninth, of those that are numbers', () => {
    // 0 to 100, one far out at either end, and gaps: the 1st of 103 is 0, the 101st is 100.
    const heights = [-1e6, ...Array.from({ length: 101 }, (_, i) => i), NaN, 1e6, Infinity]
    expect(spreadOf(heights)).toEqual([0, 100])
  })

  it('is taken from at most so many, evenly', () => {
    // Every 10th: 0 to 990; the 2nd of 100, and the 99th.
    const heights = Float32Array.from({ length: 1000 }, (_, i) => i)
    expect(spreadOf(heights, 100)).toEqual([10, 980])
    // Of 150, every 2nd, so no more than 100: 0 to 148, 75 of them; the 2nd, and the 74th.
    expect(spreadOf(heights.subarray(0, 150), 100)).toEqual([2, 146])
  })

  it('of one value is widened by one; of none, from 0 to 1', () => {
    expect(spreadOf([5, 5, NaN, 5])).toEqual([5, 6])
    expect(spreadOf([NaN, NaN])).toEqual([0, 1])
    expect(spreadOf([])).toEqual([0, 1])
  })
})

describe('the exaggeration', () => {
  it('makes the heights’ range a quarter of the narrower side, within 1 and the most', () => {
    // 1,000 by 500 µm, heights over 5 µm: 500 / 4 / 5 = 25.
    expect(exaggerationFor([100, 105], [1000, 500])).toBe(25)
    // 90 / 4 / 3 = 7.5, rounded.
    expect(exaggerationFor([0, 3], [90, 100])).toBe(8)
    // A steep map isn't flattened, nor a flat one stretched past the most.
    expect(exaggerationFor([0, 1000], [100, 100])).toBe(1)
    expect(exaggerationFor([0, 0.001], [100, 100])).toBe(MOST_EXAGGERATION)
  })
})

describe('the map as an image', () => {
  it('is its heights through the preset’s colours over the range, its gaps clear', () => {
    const pixels = mapPixelsOf([0, 10, NaN, 5, -3, 13], [3, 2], [0, 10], 'grey')
    const at = (i: number) => [...pixels.subarray(i * 4, i * 4 + 4)]
    expect(at(0)).toEqual([0, 0, 0, 255])
    expect(at(1)).toEqual([255, 255, 255, 255])
    expect(at(2)).toEqual([0, 0, 0, 0])
    expect(at(3)).toEqual([128, 128, 128, 255])
    // Beyond the range, its ends.
    expect(at(4)).toEqual([0, 0, 0, 255])
    expect(at(5)).toEqual([255, 255, 255, 255])
  })

  it('takes the preset’s colours at the range’s ends', () => {
    const pixels = mapPixelsOf([2, 4], [2, 1], [2, 4], 'coolWarm')
    const ends = colours('coolWarm', [0, 1])
    const rgb = (k: number) => ends[k]!.slice(1).map((c) => Math.round(c * 255))
    expect([...pixels.subarray(0, 3)]).toEqual(rgb(0))
    expect([...pixels.subarray(4, 7)]).toEqual(rgb(ends.length - 1))
  })

  it('counts its gaps', () => {
    expect(gapsOf(Float32Array.from([1, NaN, Infinity, 2, NaN]))).toBe(3)
    expect(gapsOf([])).toBe(0)
  })
})
