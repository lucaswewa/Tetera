// The stage as more than one feature reads it (P4.06b, P4.07a): each axis's travel, a coordinate's
// places by the stage's resolution, and a place rounded to them.
import { describe, expect, it } from 'vitest'
import { STAGE } from '../../test/stage'
import { MOST_PLACES, places, rounded, travel, type Capabilities } from './stage'

describe("the stage's travel and places", () => {
  it("gives each axis's travel, and none for an axis the stage hasn't", () => {
    const caps = STAGE as Capabilities
    expect(travel(caps, 'x')).toEqual({ min: 0, max: 100_000 })
    expect(travel(caps, 'y')).toEqual({ min: 0, max: 75_000 })
    expect(travel(caps, 'z')).toEqual({ min: 0, max: 10_000 })
    const flat = { ...caps, axes: caps.axes.filter((a) => a.axis !== 'z') }
    expect(travel(flat, 'z')).toBeUndefined()
  })

  it('shows a coordinate to as many places as the resolution needs, and no more', () => {
    const cases: [number, number][] = [
      [0.3125, 1],
      [0.1, 1],
      [0.09, 2],
      [0.01, 2],
      [0.005, 3],
      [1, 0],
      [2.5, 0],
      [1e-6, MOST_PLACES],
    ]
    for (const [resolution, shown] of cases) expect(places(resolution), `${resolution}`).toBe(shown)
    // A resolution that isn't one: as many as are ever shown.
    for (const none of [0, -1, Number.NaN]) expect(places(none), `${none}`).toBe(MOST_PLACES)
    expect(MOST_PLACES).toBe(3)
  })

  it('rounds a place to the places shown, for a field to start from', () => {
    const caps = STAGE as Capabilities
    expect(rounded({ x: 2_000.0625, y: 1.3125, z: 999.96 }, caps)).toEqual({
      x: 2_000.1,
      y: 1.3,
      z: 1_000,
    })
  })
})
