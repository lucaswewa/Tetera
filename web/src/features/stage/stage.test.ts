// The stage as its panel shows it (P4.06b): each axis's travel, and a coordinate's places by the
// stage's resolution; and a way as the image shows it, through a calibration's matrix (P4.06c″).
import { describe, expect, it } from 'vitest'
import { STAGE } from '../../../test/stage'
import type { Way } from './keys'
import { MOST_PLACES, imageWay, places, travel, type Capabilities } from './stage'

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
})

describe('a way as the image shows it', () => {
  const WAYS = {
    right: { axis: 'x', sign: 1 },
    left: { axis: 'x', sign: -1 },
    up: { axis: 'y', sign: 1 },
    down: { axis: 'y', sign: -1 },
  } as const satisfies Record<string, Way>
  /** A camera turned by `degrees`, 0.12 µm a pixel: the four ways' moves, and their jogs. */
  const ways = (degrees: number) => {
    const turn = (degrees * Math.PI) / 180
    const [cos, sin] = [0.12 * Math.cos(turn), 0.12 * Math.sin(turn)]
    const matrix = [
      [cos, -sin],
      [sin, cos],
    ]
    return Object.entries(WAYS).map(([name, way]) => {
      const { move, jog } = imageWay(way, matrix)
      const to = [move.x, move.y].map((v) => Number(v.toFixed(6)) + 0)
      return [name, to, `${jog.sign > 0 ? '+' : '−'}${jog.axis}`]
    })
  }

  it("is 1 µm along the image's rows or columns, up being the rows' other way, and jogs the stage's axis nearest", () => {
    // A camera that isn't turned: its rows run down the stage's +y.
    expect(ways(0)).toEqual([
      ['right', [1, 0], '+x'],
      ['left', [-1, 0], '−x'],
      ['up', [0, -1], '−y'],
      ['down', [0, 1], '+y'],
    ])
    const [cos, sin] = [0.866025, 0.5]
    expect(ways(30)).toEqual([
      ['right', [cos, sin], '+x'],
      ['left', [-cos, -sin], '−x'],
      ['up', [sin, -cos], '−y'],
      ['down', [-sin, cos], '+y'],
    ])
    expect(ways(120)).toEqual([
      ['right', [-sin, cos], '+y'],
      ['left', [sin, -cos], '−y'],
      ['up', [cos, sin], '+x'],
      ['down', [-cos, -sin], '−x'],
    ])
  })

  it("jogs both of the stage's axes, at any turn", () => {
    for (let degrees = 0; degrees < 360; degrees += 15) {
      const jogs = ways(degrees).map(([, , jog]) => jog)
      expect([...new Set(jogs)], `${degrees}°`).toHaveLength(4)
    }
  })
})
