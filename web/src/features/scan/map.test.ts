// The plan's map in numbers (P4.07a′): what a plan covers and the box it is drawn in; its tiles
// and the way between them, in the plan's order, for as many as a plan holds; and a z pattern's
// ruler, +z up, about a lone plane too.
import { describe, expect, it } from 'vitest'
import { planOf } from '../../../test/scan'
import { MOST_POSITIONS } from './form'
import { covered, ends, planesPath, routePath, ruler, tilesPath, viewBox } from './map'

const AREA = { kind: 'snake', x0: 2_000, y0: 2_000, x1: 2_200, y1: 2_060, overlap: 0.1 } as const
const area = () => planOf(AREA, [3, 2], 10)

describe("an area's map", () => {
  it('covers every field, not only the places', () => {
    const box = covered(area())
    expect(box.x).toBeCloseTo(2_000 - 54.72)
    expect(box.y).toBeCloseTo(2_000 - 36.48)
    expect(box.width).toBeCloseTo(200 + 109.44)
    expect(box.height).toBeCloseTo(60 + 72.96)
  })

  it('is drawn in a box with its margin all round', () => {
    const box = { x: 10, y: 20, width: 300, height: 100 }
    expect(viewBox(box)).toBe('10 20 300 100')
    expect(viewBox(box, 5.005)).toBe('5 15 310.01 110.01')
  })

  it('draws each tile as its field about its place, in the plan’s order', () => {
    const tiles = tilesPath(area()).split(/(?=M)/)
    expect(tiles).toHaveLength(6)
    expect(tiles[0]).toBe('M1945.28 1963.52h109.44v72.96h-109.44z')
    expect(tiles[3]).toBe('M2145.28 2023.52h109.44v72.96h-109.44z')
  })

  it('draws some of them, from one to before another', () => {
    const tiles = tilesPath(area()).split(/(?=M)/)
    expect(tilesPath(area(), 0, 2)).toBe(tiles.slice(0, 2).join(''))
    expect(tilesPath(area(), 4, 5)).toBe(tiles[4])
    expect(tilesPath(area(), 6, 7)).toBe('')
  })

  it('goes from tile to tile in the plan’s order, every other row backwards', () => {
    expect(routePath(area())).toBe('M2000 2000L2100 2000L2200 2000L2200 2060L2100 2060L2000 2060')
  })

  it('holds as many tiles as a plan does', () => {
    const plan = planOf(AREA, [MOST_POSITIONS / 100, 100], 1)
    expect(covered(plan).width).toBeCloseTo(99_900 + 109.44)
    expect(tilesPath(plan).match(/z/g)).toHaveLength(MOST_POSITIONS)
    expect(routePath(plan).match(/L/g)).toHaveLength(MOST_POSITIONS - 1)
  })
})

describe("a z pattern's ruler", () => {
  it('draws its planes, all or some of them, each a line across, in thousandths', () => {
    const plan = planOf({ kind: 'z_range', from: 1_002, to: 1_006, step: 1 }, [1, 5], 5)
    const planes = planesPath(plan, ruler(plan)).split(/(?=M)/)
    expect(planes).toEqual(['M0 1000H100', 'M0 750H100', 'M0 500H100', 'M0 250H100', 'M0 0H100'])
    expect(planesPath(plan, ruler(plan), 1, 3)).toBe('M0 750H100M0 500H100')
  })

  it('runs from its highest plane at the top to its lowest', () => {
    const plan = planOf({ kind: 'z_range', from: 1_002, to: 1_012, step: 1 }, [1, 11], 5)
    const { foot, top, down } = ruler(plan)
    expect([foot, top]).toEqual([1_002, 1_012])
    expect([1_012, 1_007, 1_002].map(down)).toEqual([0, 0.5, 1])
    expect(down(1_013)).toBeLessThan(0)
    expect(down(1_001)).toBeGreaterThan(1)
  })

  it('has a lone plane in its middle, half a step either side', () => {
    const { foot, top, down } = ruler(planOf({ kind: 'z_around', planes: 1, step: 4 }, [1, 1], 1))
    expect([foot, top]).toEqual([1_000, 1_004])
    expect([1_004, 1_002, 1_000].map(down)).toEqual([0, 0.5, 1])
  })
})

it('finds the ends of what is in no order', () => {
  expect(ends([3, -1, 7, 2])).toEqual([-1, 7])
})
