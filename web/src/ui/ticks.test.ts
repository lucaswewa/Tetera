// Round numbers along an axis (P4.07b′, P4.10c‴): steps of 1, 2 or 5 of a power of ten, as few as
// the most allowed, from the first multiple at or past the start to the last at or before the end.
import { describe, expect, it } from 'vitest'
import { ticks } from './ticks'

describe('round numbers', () => {
  it.each([
    [0, 10, 5, [0, 2, 4, 6, 8, 10]],
    [0, 1, 3, [0, 0.5, 1]],
    [0, 0.3, 3, [0, 0.1, 0.2, 0.3]],
    [997, 1_013, 5, [1_000, 1_005, 1_010]],
    [0, 2_600_000, 3, [0, 1_000_000, 2_000_000]],
    [5, 5, 4, [5]],
  ])('from %d to %d, at most %d steps', (from, to, most, wanted) => {
    expect(ticks(from, to, most)).toEqual(wanted)
  })
})
