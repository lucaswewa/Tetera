// A depth map as a surface (P4.10c″, ADR-0042): its mesh, built here so that it is tested
// without a browser, as OScope's ADR-0054 has it. Two triangles a square of four pixels, every
// n-th pixel's, so that it holds at most 512 by 512 squares; a square with a corner that isn't a
// number, where the depth was unclear, is left out, and the surface has a gap there. Its points
// are where the pixels are, µm, and its heights the map's, µm; the colours go by the heights.
import type { Preset } from './presets'
import { lookupOf } from './slices'

/** The most squares the mesh holds along a side. */
export const MOST_SQUARES = 512

/** The most the heights are exaggerated. */
export const MOST_EXAGGERATION = 100

/** A width and a height, pixels. */
export type Sides = readonly [number, number]

/** A surface as VTK.js takes it. */
export interface Mesh {
  /** Its points, x, y and z each: a pixel's place, µm, and its height. */
  readonly points: Float32Array
  /** Its triangles, each as VTK.js has a cell: 3, then its points. */
  readonly polys: Uint32Array
  /** Each point's height, what its colour goes by. */
  readonly values: Float32Array
  /** How many squares it holds, and how many it leaves out as gaps. */
  readonly squares: number
  readonly gaps: number
  /** Every how many pixels a point is taken, along each side. */
  readonly stride: number
}

/** Every how many pixels a point is taken, for a map of `sides`: at most `most` squares a side. */
export const strideOf = ([w, h]: Sides, most = MOST_SQUARES): number =>
  Math.max(1, Math.ceil((Math.max(w, h) - 1) / most))

/** The pixels taken along a side of `n`, every `stride`-th: the last always, so none is cut off. */
export function takenOf(n: number, stride: number): number[] {
  const taken: number[] = []
  for (let at = 0; at < n - 1; at += stride) taken.push(at)
  if (n > 0) taken.push(n - 1)
  return taken
}

/** The mesh of a map of `sides`, its `heights` row by row, a pixel `spacing` µm across and down. */
export function meshOf(
  heights: ArrayLike<number>,
  [w, h]: Sides,
  spacing: Sides,
  most = MOST_SQUARES,
): Mesh {
  const stride = strideOf([w, h], most)
  const [across, down] = [takenOf(w, stride), takenOf(h, stride)]
  // Where a height isn't a number, the point is at the lowest, which is in the bounds already:
  // no triangle holds it.
  let lowest = Infinity
  for (let i = 0; i < heights.length; i++) {
    const height = heights[i]!
    if (Number.isFinite(height) && height < lowest) lowest = height
  }
  if (lowest === Infinity) lowest = 0
  const n = across.length * down.length
  const points = new Float32Array(n * 3)
  const values = new Float32Array(n)
  const known = new Uint8Array(n)
  let k = 0
  for (const y of down) {
    for (const x of across) {
      const height = heights[y * w + x]!
      const isKnown = Number.isFinite(height)
      known[k] = isKnown ? 1 : 0
      values[k] = isKnown ? height : lowest
      points.set([x * spacing[0], y * spacing[1], values[k]!], k * 3)
      k++
    }
  }
  const cells: number[] = []
  let gaps = 0
  const row = across.length
  for (let j = 0; j + 1 < down.length; j++) {
    for (let i = 0; i + 1 < row; i++) {
      const [a, b, c, d] = [j * row + i, j * row + i + 1, (j + 1) * row + i + 1, (j + 1) * row + i]
      if (!known[a] || !known[b] || !known[c] || !known[d]) {
        gaps++
        continue
      }
      cells.push(3, a, b, c, 3, a, c, d)
    }
  }
  const polys = Uint32Array.from(cells)
  return { points, polys, values, squares: polys.length / 8, gaps, stride }
}

/** The share of heights at either end that the colours and the first exaggeration leave out. */
export const TAILS = 0.01

/** The most heights the spread is taken from: evenly, from those there are. */
export const MOST_SPREAD = 65_536

/** Where `heights` mostly lie: from the hundredth of them to the ninety-ninth, of those that are
 * numbers, so that the few far out at a gap's edge don't wash the rest out; taken from at most
 * `most` of them, evenly. A spread of one value is widened by one; of none, from 0 to 1. */
export function spreadOf(heights: ArrayLike<number>, most = MOST_SPREAD): [number, number] {
  const step = Math.max(1, Math.ceil(heights.length / most))
  const taken: number[] = []
  for (let i = 0; i < heights.length; i += step) {
    const height = heights[i]!
    if (Number.isFinite(height)) taken.push(height)
  }
  if (taken.length === 0) return [0, 1]
  taken.sort((a, b) => a - b)
  const at = (share: number) => taken[Math.round(share * (taken.length - 1))]!
  const [lo, hi] = [at(TAILS), at(1 - TAILS)]
  return lo === hi ? [lo, lo + 1] : [lo, hi]
}

/** The exaggeration a surface is first shown at: the one that makes its heights' `range`, where
 * they mostly lie, a quarter of its narrower side, `extent` µm; never less than 1, nor more than
 * the most. */
export function exaggerationFor(range: readonly [number, number], extent: Sides): number {
  const wanted = Math.min(...extent) / 4 / (range[1] - range[0])
  return Math.min(Math.max(Math.round(wanted), 1), MOST_EXAGGERATION)
}

/** A map of `sides` as an image's pixels, its `heights` through `preset`'s colours over `range`:
 * those that aren't numbers clear. */
export function mapPixelsOf(
  heights: ArrayLike<number>,
  [w, h]: Sides,
  range: readonly [number, number],
  preset: Preset,
): Uint8ClampedArray {
  const lookup = lookupOf(preset)
  const [lo, hi] = range
  const pixels = new Uint8ClampedArray(w * h * 4)
  for (let i = 0; i < w * h; i++) {
    const height = heights[i]!
    if (!Number.isFinite(height)) continue
    const value = Math.round(((Math.min(Math.max(height, lo), hi) - lo) / (hi - lo)) * 255)
    pixels.set([lookup[value * 3]!, lookup[value * 3 + 1]!, lookup[value * 3 + 2]!, 255], i * 4)
  }
  return pixels
}

/** How many of `heights` aren't numbers. */
export function gapsOf(heights: ArrayLike<number>): number {
  let gaps = 0
  for (let i = 0; i < heights.length; i++) if (!Number.isFinite(heights[i]!)) gaps++
  return gaps
}
