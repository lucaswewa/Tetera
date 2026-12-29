// What may spoil a scan (P4.07a″): the bytes its tiles hold, the disk its data goes to, and each
// warning with its cause and without.
import { describe, expect, it } from 'vitest'
import { CAPABILITIES } from '../../../test/camera'
import { planOf } from '../../../test/scan'
import { free, size, warnings, type Known } from './warnings'

type Camera = Parameters<typeof size>[1]
const AREA = { kind: 'snake', x0: 0, y0: 0, x1: 9, y1: 9, overlap: 0.1 } as const

describe('what a scan holds', () => {
  it('is two bytes for each of the whole sensor’s pixels, a tile', () => {
    const plan = planOf(AREA, [3, 2], 1)
    expect(size(plan, CAPABILITIES as Camera, false)).toBe(6 * 912 * 608 * 2)
    // Straightened, the raw is kept beside them.
    expect(size(plan, CAPABILITIES as Camera, true)).toBe(2 * 6 * 912 * 608 * 2)
  })

  it('isn’t known of a camera that says no mode', () => {
    expect(
      size(planOf(AREA, [3, 2], 1), { ...CAPABILITIES, modes: [] } as Camera, false),
    ).toBeUndefined()
  })
})

it('finds the data’s disk among them, wherever it is', () => {
  const data = { role: 'data', path: '/data', total: 10, free: 3 }
  const scratch = { role: 'scratch', path: '/scratch', total: 10, free: 7 }
  expect([free([data, scratch]), free([scratch, data]), free([scratch]), free([])]).toEqual([
    3,
    3,
    undefined,
    undefined,
  ])
})

describe('the warnings', () => {
  const fine: Known = { objective: '20x', nominal: false, area: true, needs: 5, free: 5 }
  it.each<[string, Partial<Known>, unknown[]]>([
    ['nothing is wrong, the disk just large enough', {}, []],
    ['no objective is fitted', { objective: null }, [{ about: 'objective' }]],
    ['the objective isn’t known yet', { objective: undefined, nominal: true }, []],
    ['the pixel size is nominal', { nominal: true }, [{ about: 'nominal', objective: '20x' }]],
    ['it is nominal, and nothing overlaps', { nominal: true, area: false }, []],
    ['the disk is a byte short', { needs: 6 }, [{ about: 'disk', needs: 6, free: 5 }]],
    ['what it needs isn’t known', { needs: undefined }, []],
    ['what is free isn’t known', { free: undefined }, []],
    ['the disk is full', { free: 0 }, [{ about: 'disk', needs: 5, free: 0 }]],
    [
      'all is wrong that can be at once',
      { nominal: true, needs: 9 },
      [
        { about: 'nominal', objective: '20x' },
        { about: 'disk', needs: 9, free: 5 },
      ],
    ],
  ])('when %s', (_, change, said) => {
    expect(warnings({ ...fine, ...change })).toEqual(said)
  })
})
