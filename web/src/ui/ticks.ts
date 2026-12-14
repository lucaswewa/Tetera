// Round numbers along a chart's axis (P4.07b′, moved here in P4.10c‴): the focus curve's and a
// depth map's profile's, each in its own feature.

/** A number along an axis, and where. */
export interface Tick {
  readonly at: number
  readonly value: number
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
