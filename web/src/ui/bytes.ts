// How much something holds, as the app shows it (P4.07a″): in the IEC's units, as the server's
// own sentences have it, with three figures; the same in every language.

/** To more than any disk here: 2⁵³, the last whole number a page counts to, is 8 PiB. */
const UNITS = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB'] as const

/** `count` bytes as a reader takes them in: `912 B`, `1.06 MiB`, `34.2 GiB`. */
export function bytes(count: number): string {
  let [value, unit] = [count, 0]
  // From 999.5 three figures would be a thousand: the next unit up.
  while (value >= 999.5 && unit < UNITS.length - 1) {
    value /= 1_024
    unit += 1
  }
  const figures = unit === 0 ? value.toFixed(0) : value.toPrecision(3)
  return `${figures} ${UNITS[unit]!}`
}
