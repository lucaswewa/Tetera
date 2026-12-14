/**
 * A depth map's profile (P4.10c‴, ADR-0042): its heights along a line drawn on it, sampled by the
 * app, so it is tested without a browser (OScope's ADR-0054). A pixel a step along the line's
 * longer side, each the nearest, so its heights are the map's own; those that aren't numbers kept
 * as gaps. Its chart's geometry: the distance along the line against the height, its runs between
 * the gaps, round numbers along its axes; and its ends' heights, with the rise from one to the
 * other, as OScope's profiles say them.
 */
import { ticks, type Tick } from '../../ui/ticks'
import type { Sides } from './surface'

/** A pixel, x and y, from the map's top left. */
export type Pixel = readonly [number, number]

/** A line drawn on the map, from one pixel to another. */
export interface Line {
  readonly from: Pixel
  readonly to: Pixel
}

/** A sample of the map along a line. */
export interface Sample {
  readonly x: number
  readonly y: number
  /** How far along the line it is, µm; pixels where a pixel's size isn't known. */
  readonly along: number
  /** The map's height there, µm: not a number in a gap. */
  readonly height: number
}

export interface Profile {
  readonly samples: readonly Sample[]
  /** The line's length, as `along` is measured. */
  readonly length: number
}

const within = (value: number, lo: number, hi: number) => Math.min(Math.max(value, lo), hi)

/** The line across a map of `sides`' middle row, from its first column to its last. */
export function middleOf([w, h]: Sides): Line {
  const y = Math.floor(h / 2)
  return { from: [0, y], to: [w - 1, y] }
}

/** `line` moved `dx` and `dy` pixels, as far as a map of `sides` holds both its ends. */
export function movedBy(line: Line, dx: number, dy: number, [w, h]: Sides): Line {
  const [xs, ys] = [
    [line.from[0], line.to[0]],
    [line.from[1], line.to[1]],
  ]
  const mx = within(dx, -Math.min(...xs), w - 1 - Math.max(...xs))
  const my = within(dy, -Math.min(...ys), h - 1 - Math.max(...ys))
  return { from: [line.from[0] + mx, line.from[1] + my], to: [line.to[0] + mx, line.to[1] + my] }
}

/** The pixel of a map of `sides` under a point `x`, `y` px from the top left of a box `width` by
 * `height` px, in which the map is drawn as large as it fits, from its top left: one on the map
 * wherever the point is; none in a box of no size. */
export function pixelAt(
  x: number,
  y: number,
  { width, height }: { width: number; height: number },
  [w, h]: Sides,
): Pixel | undefined {
  const scale = Math.min(width / w, height / h)
  if (!(scale > 0)) return undefined
  return [within(Math.floor(x / scale), 0, w - 1), within(Math.floor(y / scale), 0, h - 1)]
}

/** The profile of `heights`, a map of `sides` each pixel `spacing` µm across and down, along
 * `line`: a pixel a step along its longer side, each the nearest. */
export function profileOf(
  heights: ArrayLike<number>,
  [w]: Sides,
  spacing: readonly [number, number],
  { from: [x0, y0], to: [x1, y1] }: Line,
): Profile {
  const [dx, dy] = [x1 - x0, y1 - y0]
  const steps = Math.max(Math.abs(dx), Math.abs(dy))
  const length = Math.hypot(dx * spacing[0], dy * spacing[1])
  const samples = Array.from({ length: steps + 1 }, (_, i) => {
    const share = steps === 0 ? 0 : i / steps
    const [x, y] = [Math.round(x0 + share * dx), Math.round(y0 + share * dy)]
    return { x, y, along: share * length, height: heights[y * w + x]! }
  })
  return { samples, length }
}

/** A profile's ends: its first and last samples that are numbers, and the rise from one to the
 * other; none if it crosses gaps alone. */
export function endsOf({
  samples,
}: Profile): { first: Sample; last: Sample; rise: number } | undefined {
  const known = samples.filter((s) => Number.isFinite(s.height))
  const [first, last] = [known[0], known.at(-1)]
  if (first === undefined || last === undefined) return undefined
  return { first, last, rise: last.height - first.height }
}

/** The chart's size, and the plot's edges in it, px as the page shows it. */
export const SIZE = { width: 480, height: 232 } as const
export const PLOT = { left: 64, right: 464, top: 32, bottom: 192 } as const

export interface Chart {
  /** Each run of samples that are numbers, two or more, as a path. */
  readonly runs: readonly string[]
  /** Each sample alone between gaps, which a path wouldn't show. */
  readonly dots: readonly { readonly x: number; readonly y: number }[]
  /** Where each sample is drawn: its height's place, if it is a number. */
  readonly at: readonly { readonly x: number; readonly y: number | undefined }[]
  readonly along: readonly Tick[]
  readonly up: readonly Tick[]
}

const px = (value: number) => Number(value.toFixed(2))

/** `profile`'s chart: along the line across, its heights up, from the lowest to the highest
 * along it; none if it crosses gaps alone. */
export function chartOf({ samples, length }: Profile): Chart | undefined {
  const heights = samples.map((s) => s.height).filter(Number.isFinite)
  if (heights.length === 0) return undefined
  let [lo, hi] = [Math.min(...heights), Math.max(...heights)]
  // A level profile is drawn level, across the middle.
  if (lo === hi) [lo, hi] = [lo - 0.5, hi + 0.5]
  const x = (along: number) => px(PLOT.left + (along / (length || 1)) * (PLOT.right - PLOT.left))
  const y = (height: number) =>
    px(PLOT.bottom - ((height - lo) / (hi - lo)) * (PLOT.bottom - PLOT.top))
  const at = samples.map((s) => ({
    x: x(s.along),
    y: Number.isFinite(s.height) ? y(s.height) : undefined,
  }))
  const runs: string[] = []
  const dots: { x: number; y: number }[] = []
  let run: { x: number; y: number }[] = []
  const end = () => {
    if (run.length === 1) dots.push(run[0]!)
    if (run.length > 1) runs.push(run.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x} ${p.y}`).join(''))
    run = []
  }
  for (const point of at) {
    if (point.y === undefined) end()
    else run.push({ x: point.x, y: point.y })
  }
  end()
  return {
    runs,
    dots,
    at,
    along: ticks(0, length, 6).map((value) => ({ at: x(value), value })),
    up: ticks(lo, hi, 5).map((value) => ({ at: y(value), value })),
  }
}

/** The sample of `count` drawn nearest to `x`, px across the chart. */
export function nearestTo(x: number, count: number): number {
  const share = (x - PLOT.left) / (PLOT.right - PLOT.left)
  return within(Math.round(share * (count - 1)), 0, count - 1)
}
