// The measurements' table (P4.10a″): a row a shape, its columns its label, kind, length, area,
// pixels, each channel's mean and deviation, and a table's count when counted; in µm or in pixels;
// and as CSV, its numbers whole.
import { describe, expect, it } from 'vitest'
import { nameOf, tableCsv, tableOf, type Measured } from './measurements'
import type { Shape } from './shapes'

const shapes: Shape[] = [
  { at: { shape: 'box', x: 0, y: 0, width: 4, height: 2 }, label: 'a nucleus' },
  { at: { shape: 'point', x: 1, y: 1 }, label: 'a, "point"' },
]
const channel = (mean: number, std: number) => ({ mean, std, min: 0, max: 255 })
const measured: Measured[] = [
  {
    length_px: 12,
    length_um: 6,
    area_px: 8,
    area_um2: 2,
    pixels: 8,
    intensity: [channel(100.25, 3.5), channel(50, 2), channel(25, 1)],
    count: 3,
  },
  {
    length_px: null,
    length_um: null,
    area_px: null,
    area_um2: null,
    pixels: 1,
    intensity: [channel(7, 0), channel(8, 0), channel(9, 0)],
    count: 0,
  },
]

describe('the measurements’ table', () => {
  it('has a row a shape, in µm, a mean and a deviation a channel, and the count', () => {
    const table = tableOf(shapes, measured, { um: true, counting: true })
    expect(table.columns.map((column) => nameOf(column, table, 3))).toEqual([
      'label',
      'kind',
      'length_um',
      'area_um2',
      'pixels',
      'mean_1',
      'std_1',
      'mean_2',
      'std_2',
      'mean_3',
      'std_3',
      'count',
    ])
    expect(table.rows).toEqual([
      ['a nucleus', 'box', 6, 2, 8, 100.25, 3.5, 50, 2, 25, 1, 3],
      ['a, "point"', 'point', null, null, 1, 7, 0, 8, 0, 9, 0, 0],
    ])
  })

  it('is in pixels where a pixel’s size isn’t known, and counts only when asked', () => {
    const one = measured.map((m) => ({ ...m, intensity: m.intensity.slice(0, 1) }))
    const table = tableOf(shapes, one, { um: false, counting: false })
    expect(table.columns.map((column) => nameOf(column, table, 1))).toEqual([
      'label',
      'kind',
      'length_px',
      'area_px',
      'pixels',
      'mean',
      'std',
    ])
    expect(table.rows[0]).toEqual(['a nucleus', 'box', 12, 8, 8, 100.25, 3.5])
  })

  it('leaves a channel a shape has no intensity of empty', () => {
    const none = [measured[0]!, { ...measured[1]!, intensity: [] }]
    const table = tableOf(shapes, none, { um: true, counting: false })
    expect(table.rows[1]).toEqual([
      'a, "point"',
      'point',
      null,
      null,
      1,
      ...Array(6).fill(undefined),
    ])
  })

  it('has no channel’s columns where no shape covers a pixel', () => {
    const none = measured.map((m) => ({ ...m, intensity: [] }))
    const table = tableOf(shapes, none, { um: true, counting: false })
    expect(table.columns).toHaveLength(5)
    expect(table.rows[0]).toEqual(['a nucleus', 'box', 6, 2, 8])
  })

  it('is written as CSV, its text quoted where it must be', () => {
    const table = tableOf(shapes, measured, { um: true, counting: true })
    expect(tableCsv(table).split('\r\n')).toEqual([
      'label,kind,length_um,area_um2,pixels,mean_1,std_1,mean_2,std_2,mean_3,std_3,count',
      'a nucleus,box,6,2,8,100.25,3.5,50,2,25,1,3',
      '"a, ""point""",point,,,1,7,0,8,0,9,0,0',
      '',
    ])
  })
})
