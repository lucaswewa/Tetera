/**
 * A focus curve as it is drawn (P4.07b′): each sweep's points and the line through them in z's
 * order, not the order taken, as the fine sweep goes back over the coarse one's peak; both on one
 * axis from 0, so a flat curve is drawn flat; and round numbers along the axes.
 */
import type { components } from '../../api/schema'

/** What the last autofocus found, as the server tells it. */
export type Autofocus = NonNullable<components['schemas']['autofocus_last_value']>
export type Focus = Autofocus['focus']
export type Sweep = Focus['curve'][number]['sweep']

/** The drawing's size, and the plot's edges in it, px as the pane shows it. */
export const SIZE = { width: 336, height: 176 } as const
export const PLOT = { left: 44, right: 324, top: 24, bottom: 148 } as const

/** A point's largest radius. */
const RADIUS = 4

/** A number along an axis, and where. */
export interface Tick {
  readonly at: number
  readonly value: number
}

export interface DrawnSweep {
  readonly sweep: Sweep
  readonly points: readonly { x: number; y: number; z: number; value: number }[]
  /** The line through them. */
  readonly line: string
  readonly radius: number
}

export interface Drawing {
  readonly sweeps: readonly DrawnSweep[]
  readonly along: readonly Tick[]
  readonly up: readonly Tick[]
  /** Where the focus is, along z, if one was found. */
  readonly focus: number | undefined
}

/** Round numbers from `from` to `to`, at most `most` steps of 1, 2 or 5 of a power of ten. */
export function ticks(from: number, to: number, most: number): number[] {
  const rough = (to - from) / most
  if (!(rough > 0)) return [from]
  const ten = 10 ** Math.floor(Math.log10(rough))
  const step = [1, 2, 5, 10].map((n) => n * ten).find((s) => s >= rough) ?? 10 * ten
  // A hair's room, as a tenth's multiples aren't exact.
  const first = Math.ceil(from / step - 1e-9)
  const last = Math.floor(to / step + 1e-9)
  return Array.from({ length: last - first + 1 }, (_, i) =>
    Number(((first + i) * step).toPrecision(12)),
  )
}

const px = (value: number) => Number(value.toFixed(2))

/** `focus`'s drawing; none of a search that measured nothing. */
export function drawing({ curve, z: found }: Focus): Drawing | undefined {
  if (curve.length === 0) return undefined
  const zs = curve.map((p) => p.z)
  const [from, to] = [Math.min(...zs), Math.max(...zs)]
  const highest = Math.max(...curve.map((p) => p.value))
  const width = PLOT.right - PLOT.left
  const x = (z: number) => px(PLOT.left + ((z - from) / (to - from || 1)) * width)
  const y = (value: number) => px(PLOT.bottom - (value / (highest || 1)) * (PLOT.bottom - PLOT.top))
  const sweeps = (['coarse', 'fine'] as const).flatMap((sweep) => {
    const points = curve
      .filter((p) => p.sweep === sweep)
      .sort((a, b) => a.z - b.z)
      .map(({ z, value }) => ({ x: x(z), y: y(value), z, value }))
    const [first, last] = [points[0], points.at(-1)]
    if (first === undefined || last === undefined) return []
    const apart = (last.x - first.x) / Math.max(1, points.length - 1)
    const radius = px(Math.min(RADIUS, Math.max(1, 0.4 * apart)))
    const line = points.map((p, i) => `${i === 0 ? 'M' : 'L'}${p.x} ${p.y}`).join('')
    return [{ sweep, points, line, radius }]
  })
  return {
    sweeps,
    along: ticks(from, to, 6).map((value) => ({ at: x(value), value })),
    up: ticks(0, highest, 4).map((value) => ({ at: y(value), value })),
    focus: typeof found === 'number' ? x(found) : undefined,
  }
}
