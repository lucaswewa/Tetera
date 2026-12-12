// What the live view reads from the server's statistics (P4.05b″): each colour's histogram as a
// line, linear or logarithmic; the saturation mask's cells as boxes in the frame's pixels; and the
// profiles through a point, each value at its 2 × 2 cell's middle.
import type { components } from '../../api/schema'
import type { Box, Point, Size } from './view'

/** The live statistics, as the server sends them once it has any. */
export type LiveStatistics = NonNullable<components['schemas']['preview_statistics_value']>

/** How a histogram's counts are scaled. */
export type Scale = 'linear' | 'log'

const clamp = (value: number, least: number, most: number) => Math.min(most, Math.max(least, value))

/** Each bin's height, 0 to 1, over the tallest bin's: linear, or logarithmic so that a few counts
 * still show beside many. All 0 when every bin is. */
export function heights(bins: readonly number[], scale: Scale): number[] {
  const scaled = bins.map((count) => (scale === 'log' ? Math.log1p(count) : count))
  const most = scaled.reduce((a, b) => Math.max(a, b), 0)
  return scaled.map((value) => (most === 0 ? 0 : value / most))
}

/** `values`, 0 to 1, as an SVG polyline's points across a `width` × `height` box: each in the
 * middle of its share of the width, 0 at the bottom. */
export function line(values: readonly number[], width: number, height: number): string {
  const per = width / values.length
  const round = (value: number) => Math.round(value * 100) / 100
  return values
    .map((value, i) => `${round((i + 0.5) * per)},${round(height * (1 - value))}`)
    .join(' ')
}

/** The saturation mask's saturated cells, as boxes in the frame's pixels, neighbours along a row
 * one box. The mask is `mask[0]` cells across and `mask[1]` down, row by row; as the server counts
 * them, pixel `x` is in cell `⌊x · mask[0] / width⌋`, so cell `k` begins at pixel `⌈k · width /
 * mask[0]⌉`. */
export function saturatedBoxes(
  mask: readonly number[],
  saturated: readonly boolean[],
  frame: Size,
): Box[] {
  const [across = 0, down = 0] = mask
  const xOf = (k: number) => Math.ceil((k * frame.width) / across)
  const yOf = (k: number) => Math.ceil((k * frame.height) / down)
  const boxes: Box[] = []
  for (let row = 0; row < down; row += 1) {
    let start: number | undefined
    for (let k = 0; k <= across; k += 1) {
      const on = k < across && saturated[row * across + k] === true
      if (on && start === undefined) start = k
      if (!on && start !== undefined) {
        const [x, y] = [xOf(start), yOf(row)]
        boxes.push({ x, y, width: xOf(k) - x, height: yOf(row + 1) - y })
        start = undefined
      }
    }
  }
  return boxes
}

/** The point the profiles run through when none is picked: the frame's middle, as the server takes
 * it. */
export const middle = (frame: Size): Point => ({
  x: Math.floor(frame.width / 2),
  y: Math.floor(frame.height / 2),
})

/** The pixel `at` is in, held inside the frame: a point for the profiles. */
export function pixelAt(at: Point, frame: Size): Point {
  return {
    x: clamp(Math.floor(at.x), 0, frame.width - 1),
    y: clamp(Math.floor(at.y), 0, frame.height - 1),
  }
}

/** A profile's values, as shares of the full scale, at the frame pixels their 2 × 2 cells' middles
 * are: the `k`th at `2k + 1`. */
export function along(values: readonly number[], full: number): { at: number; share: number }[] {
  return values.map((value, k) => ({ at: 2 * k + 1, share: clamp(value / full, 0, 1) }))
}

/** Whether `statistics` hold the profiles through `point`, for a frame of `frame`'s size. */
export function through(statistics: LiveStatistics, point: Point, frame: Size): boolean {
  return (
    statistics.row === point.y &&
    statistics.column === point.x &&
    statistics.row_profile[0]?.length === Math.floor(frame.width / 2) &&
    statistics.column_profile[0]?.length === Math.floor(frame.height / 2)
  )
}
