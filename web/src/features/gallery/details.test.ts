// A dataset's details in plain values: figures, times and JSON as a reader takes them in.
import { describe, expect, it } from 'vitest'
import { figures, isMap, shown, since } from './details'

describe('a number', () => {
  it('has seven figures at most, and no tail of a binary fraction', () => {
    expect(figures(1001.8737223578239)).toBe('1001.874')
    expect(figures(0.12)).toBe('0.12')
    expect(figures(0.1 + 0.2)).toBe('0.3')
    expect(figures(5472)).toBe('5472')
  })

  it('of ns is the seconds since the first', () => {
    expect(since(4_517_003_505, 4_517_003_505)).toBe('0.000')
    expect(since(4_517_003_505, 6_017_003_505)).toBe('1.500')
  })
})

describe('a JSON value', () => {
  it('is its named parts, those with nothing in them left out', () => {
    expect(
      shown({
        working_distance_mm: 20,
        roi: null,
        nothing: { in: null },
        binning: { x: 1, y: 2 },
        on: false,
      }),
    ).toEqual({
      group: [
        ['working distance mm', { text: '20' }],
        [
          'binning',
          {
            group: [
              ['x', { text: '1' }],
              ['y', { text: '2' }],
            ],
          },
        ],
        ['on', { text: 'false' }],
      ],
    })
  })

  it('in a list is on one line, as JSON if it isn’t plain', () => {
    expect(shown([2154.5119999999997, 'a', null])).toEqual({ text: '2154.512, a, null' })
    expect(shown([[1, 2], { a: 1 }])).toEqual({ text: '[[1,2],{"a":1}]' })
    expect(shown([])).toEqual({ text: '' })
  })
})

describe('a map', () => {
  const info = (kind: string, about?: object) => ({ id: 'a', kind, name: 'a', about }) as never
  it('is an image of one channel of 32-bit floats', () => {
    expect(isMap(info('image', { channels: 1, sample: 'f32' }))).toBe(true)
    expect(isMap(info('image', { channels: 3, sample: 'f32' }))).toBe(false)
    expect(isMap(info('image', { channels: 1, sample: 'u8' }))).toBe(false)
    expect(isMap(info('labels', { channels: 1, sample: 'f32' }))).toBe(false)
    expect(isMap(info('image'))).toBe(false)
  })
})
