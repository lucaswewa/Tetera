// A focus curve in its drawing's numbers (P4.07b′): each sweep in z's order on its own line, though
// the fine one was taken after, back over the coarse one; one axis up, from 0; the focus where it
// is; and round numbers along both.
import { describe, expect, it } from 'vitest'
import { flat, search } from '../../../test/focus'
import { drawing, PLOT, ticks } from './curve'

const drawn = (found = search()) => drawing(found.focus)!
/** The places a line goes through. */
const through = (line: string) =>
  [...line.matchAll(/[ML]([\d.]+) ([\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])] as const)

describe('a focus curve', () => {
  it('is two lines, each through its own sweep’s points from the lowest z up', () => {
    const { sweeps } = drawn()
    expect(sweeps.map((s) => [s.sweep, s.points.length])).toEqual([
      ['coarse', 9],
      ['fine', 5],
    ])
    for (const { line, points } of sweeps) {
      expect(line.match(/M/g)).toHaveLength(1)
      const places = through(line)
      expect(places).toEqual(points.map((p) => [p.x, p.y]))
      const along = places.map(([x]) => x)
      expect(along).toEqual([...along].sort((a, b) => a - b))
    }
  })

  it('is in z’s order though the server’s isn’t', () => {
    const found = search()
    found.focus.curve.reverse()
    expect(drawn(found)).toEqual(drawn())
  })

  it('goes from edge to edge, the sharpest at the top', () => {
    const [coarse, fine] = drawn().sweeps
    expect([coarse!.points[0]!.x, coarse!.points.at(-1)!.x]).toEqual([PLOT.left, PLOT.right])
    const tops = fine!.points.map((p) => p.y)
    expect(Math.min(...tops)).toBe(PLOT.top)
    expect(fine!.points[1]).toMatchObject({ z: 1_002, y: PLOT.top })
  })

  it('has its focus where it lies among the points', () => {
    const { focus, sweeps } = drawn()
    const fine = sweeps[1]!.points
    expect(focus).toBeGreaterThan(fine[1]!.x)
    expect(focus).toBeLessThan(fine[2]!.x)
    expect(focus).toBeCloseTo(PLOT.left + (5.2 / 16) * (PLOT.right - PLOT.left), 1)
  })

  it('that is flat is drawn flat, near the top, with no focus and no fine sweep', () => {
    const { sweeps, focus } = drawn(flat())
    expect(sweeps.map((s) => s.sweep)).toEqual(['coarse'])
    const heights = sweeps[0]!.points.map((p) => p.y)
    expect(Math.max(...heights) - Math.min(...heights)).toBeLessThan(1)
    expect(focus).toBeUndefined()
  })

  it('has smaller points the closer they are, and never none to see', () => {
    const [coarse, fine] = drawn().sweeps
    expect(coarse!.radius).toBe(4)
    expect(fine!.radius).toBe(4)
    const many = (n: number) =>
      drawing({
        ...search().focus,
        curve: Array.from({ length: n }, (_, z) => ({ z, value: 1, sweep: 'coarse' as const })),
      })!.sweeps[0]!.radius
    expect(many(41)).toBeCloseTo(0.4 * 7)
    expect(many(2_001)).toBe(1)
  })

  it('of one place, or of nothing but black, is drawn all the same', () => {
    const curve = [{ z: 1_000, value: 0, sweep: 'coarse' as const }]
    const one = drawing({ ...search().focus, z: null, curve })!
    expect(one.sweeps[0]!.points).toEqual([{ x: PLOT.left, y: PLOT.bottom, z: 1_000, value: 0 }])
    expect(one.along).toEqual([{ at: PLOT.left, value: 1_000 }])
    // No number up it that nothing measured reached.
    expect(one.up).toEqual([{ at: PLOT.bottom, value: 0 }])
  })

  it('of nothing isn’t drawn', () => {
    expect(drawing({ ...search().focus, curve: [] })).toBeUndefined()
  })

  it('has round numbers along it, and up from 0', () => {
    const { along, up } = drawn()
    expect(along.map((tick) => tick.value)).toEqual([1_000, 1_005, 1_010])
    expect(along[0]!.at).toBeCloseTo(PLOT.left + (3 / 16) * (PLOT.right - PLOT.left), 1)
    expect(up.map((tick) => tick.value)).toEqual([0, 0.5])
    expect(up[0]!.at).toBe(PLOT.bottom)
  })
})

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
