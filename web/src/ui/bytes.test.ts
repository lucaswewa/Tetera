// How much something holds (P4.07a″): three figures, the unit that keeps them under a thousand.
import { expect, it } from 'vitest'
import { bytes } from './bytes'

it.each([
  [0, '0 B'],
  [912, '912 B'],
  [999, '999 B'],
  [1_000, '0.977 KiB'],
  [1_024, '1.00 KiB'],
  [1_108_992, '1.06 MiB'],
  [39_923_712, '38.1 MiB'],
  [1_022 * 2 ** 20, '0.998 GiB'],
  [308 * 2 ** 30, '308 GiB'],
  [2 ** 40, '1.00 TiB'],
  [2 ** 50, '1.00 PiB'],
])('says %d bytes as %s', (count, said) => {
  expect(bytes(count)).toBe(said)
})
