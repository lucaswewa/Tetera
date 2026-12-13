// A run's values as a table (P4.09b′): its columns, its rows, and sorting.
import { describe, expect, it } from 'vitest'
import { frameOf } from '../../../test/gallery'
import { figures, sorted, tableOf, type Row } from './table'

const valued = (index: number, values: unknown, name?: string) =>
  frameOf(index, { values, ...(name === undefined ? {} : { name }) } as never)

describe('a run’s values as a table', () => {
  it('has a column a scalar, and one a name of a table, in the order first seen', () => {
    const { columns, rows } = tableOf([
      valued(0, { count: 3, stats: { 'mean.0': 1.5, pixels: 4 } }, 'a'),
      valued(1, { stats: { 'mean.0': 2, 'std.0': 0.5 }, count: 5, area: 7 }),
    ])
    expect(columns).toEqual([
      { key: 'count', output: 'count' },
      { key: 'stats.mean.0', output: 'stats', name: 'mean.0' },
      { key: 'stats.pixels', output: 'stats', name: 'pixels' },
      { key: 'stats.std.0', output: 'stats', name: 'std.0' },
      { key: 'area', output: 'area' },
    ])
    expect(rows.map(({ index, name, cells }) => [index, name, Object.fromEntries(cells)])).toEqual([
      [0, 'a', { count: 3, 'stats.mean.0': 1.5, 'stats.pixels': 4 }],
      [1, null, { count: 5, 'stats.mean.0': 2, 'stats.std.0': 0.5, area: 7 }],
    ])
  })

  it('leaves out what isn’t a number, and a frame without values', () => {
    const { columns, rows } = tableOf([
      valued(0, { text: 'x', list: [1], nothing: null, stats: { a: 'b', n: 1 } }),
      valued(1, null),
      valued(2, [3]),
    ])
    expect(columns.map(({ key }) => key)).toEqual(['stats.n'])
    expect(rows.map(({ cells }) => cells.size)).toEqual([1, 0, 0])
  })

  it('has no columns without values', () => {
    expect(tableOf([valued(0, {})])).toEqual({
      columns: [],
      rows: [{ index: 0, name: null, cells: new Map() }],
    })
  })
})

describe('sorting', () => {
  const row = (index: number, value?: number): Row => ({
    index,
    name: null,
    cells: new Map(value === undefined ? [] : [['v', value]]),
  })
  const rows = [row(0, 3), row(1), row(2, 1), row(3, 3), row(4, -2), row(5)]
  const order = (key: string | undefined, direction: 'ascending' | 'descending') =>
    sorted(rows, key, direction).map(({ index }) => index)

  it('sorts by a column, ascending and descending, one without a value last, ties by place', () => {
    expect(order('v', 'ascending')).toEqual([4, 2, 0, 3, 1, 5])
    expect(order('v', 'descending')).toEqual([0, 3, 2, 4, 1, 5])
  })

  it('sorts by place with no column, and keeps the rows given', () => {
    expect(order(undefined, 'descending')).toEqual([5, 4, 3, 2, 1, 0])
    expect(order(undefined, 'ascending')).toEqual([0, 1, 2, 3, 4, 5])
    expect(order('none', 'ascending')).toEqual([0, 1, 2, 3, 4, 5])
    expect(rows.map(({ index }) => index)).toEqual([0, 1, 2, 3, 4, 5])
  })
})

it('shows a number to seven figures', () => {
  expect([figures(224.40873), figures(19961860), figures(0.000123456789), figures(3)]).toEqual([
    '224.4087',
    '19961860',
    '0.0001234568',
    '3',
  ])
})
