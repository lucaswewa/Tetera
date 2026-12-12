// A way as the image shows it, through a calibration's matrix (P4.06c″).
import { describe, expect, it } from 'vitest'
import type { Way } from './keys'
import { imageWay } from './stage'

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
