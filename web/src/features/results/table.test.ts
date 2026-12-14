import { describe, expect, it } from 'vitest'
import { columnsOf, keyOf, order, parseCsv, readTable, shownAs, type Column } from './table'

const COLUMNS: Column[] = [
  { name: 'nucleus', type: 'integer' },
  { name: 'x', type: 'number', unit: 'px' },
  { name: 'note', type: 'text' },
  { name: 'edge', type: 'boolean' },
]

describe('a table’s columns', () => {
  it('are those its artifact says it has, with their units', () => {
    const about = {
      columns: [
        { name: 'nucleus', type: 'integer', summary: 'Its number' },
        { name: 'x', type: 'number', unit: 'px' },
        { name: 'y', type: 'number', unit: null },
      ],
      rows: 3,
    }
    expect(columnsOf(about)).toEqual([
      { name: 'nucleus', type: 'integer' },
      { name: 'x', type: 'number', unit: 'px' },
      { name: 'y', type: 'number' },
    ])
  })

  it('are refused where it doesn’t say what they are', () => {
    const refused = /doesn’t say what its columns are/
    expect(() => columnsOf(undefined)).toThrow(refused)
    expect(() => columnsOf({ rows: 3 })).toThrow(refused)
    expect(() => columnsOf({ columns: [{ name: 'x', type: 'date' }] })).toThrow(refused)
    expect(() => columnsOf({ columns: [{ type: 'number' }] })).toThrow(refused)
    expect(() => columnsOf({ columns: [{ name: 'x' }] })).toThrow(refused)
    expect(() => columnsOf({ columns: [{ name: 'x', type: 'number', unit: 3 }] })).toThrow(refused)
    expect(() => columnsOf({ columns: [null] })).toThrow(refused)
  })
})

describe('a table’s file', () => {
  it('is read as the store writes it: each line ended by CR LF, a cell with nothing none', () => {
    expect(parseCsv('a,b,c\r\n1,,x\r\n')).toEqual([
      ['a', 'b', 'c'],
      ['1', null, 'x'],
    ])
  })

  it('holds in quotes text with commas, quotes doubled, and lines’ ends', () => {
    expect(parseCsv('"a, b","say ""hi""","one\r\ntwo",""\r\n')).toEqual([
      ['a, b', 'say "hi"', 'one\r\ntwo', ''],
    ])
  })

  it('is read with lines ended by LF alone, or the last not ended', () => {
    expect(parseCsv('a,b\n1,2')).toEqual([
      ['a', 'b'],
      ['1', '2'],
    ])
    expect(parseCsv('a,\n')).toEqual([['a', null]])
    expect(parseCsv('a,')).toEqual([['a', null]])
    expect(parseCsv('"x"')).toEqual([['x']])
    expect(parseCsv('""')).toEqual([['']])
    expect(parseCsv('')).toEqual([])
  })

  it('keeps a quote within a cell that doesn’t start with one', () => {
    expect(parseCsv('a"b,c\r\n')).toEqual([['a"b', 'c']])
  })

  it('is a table, each cell by its column’s type', () => {
    const text = 'nucleus,x,note,edge\r\n1,2.5,a,true\r\n2,,"",false\r\n3,x, ,yes\r\n'
    expect(readTable(text, COLUMNS)).toEqual({
      columns: COLUMNS,
      rows: [
        [1, 2.5, 'a', true],
        [2, null, '', false],
        // A number that isn't one is none, as is true or false that isn't.
        [3, null, ' ', null],
      ],
    })
    expect(readTable('nucleus,x,note,edge\r\n 4 , ,a\r\n', COLUMNS).rows).toEqual([
      [4, null, 'a', null],
    ])
  })

  it('is refused where its first line doesn’t name its columns', () => {
    expect(() => readTable('nucleus,y,note,edge\r\n', COLUMNS)).toThrow(
      'the table’s columns are nucleus, y, note, edge, not those its artifact says',
    )
    expect(() => readTable('nucleus,x,note\r\n', COLUMNS)).toThrow(/not those/)
    expect(() => readTable('', COLUMNS)).toThrow(/not those/)
  })
})

describe('a table’s rows', () => {
  const rows = [
    [3, 2.5, 'b', true],
    [1, null, 'a', false],
    [2, -1, 'c', null],
    [4, 2.5, 'B', true],
  ]

  it('are as read, or the other way round, by no column', () => {
    expect(order(rows, undefined, 'ascending')).toEqual([0, 1, 2, 3])
    expect(order(rows, undefined, 'descending')).toEqual([3, 2, 1, 0])
  })

  it('are sorted by numbers, those of one value as read, and none last either way', () => {
    expect(order(rows, 0, 'ascending')).toEqual([1, 2, 0, 3])
    expect(order([[10], [9], [100]], 0, 'ascending')).toEqual([1, 0, 2])
    expect(order([[null], [1], [null], [0]], 0, 'ascending')).toEqual([3, 1, 0, 2])
    expect(order([[null], [1], [null], [0]], 0, 'descending')).toEqual([1, 3, 0, 2])
    expect(order(rows, 1, 'ascending')).toEqual([2, 0, 3, 1])
    expect(order(rows, 1, 'descending')).toEqual([0, 3, 2, 1])
  })

  it('are sorted by text as the language orders it, and false before true', () => {
    expect(order(rows, 2, 'ascending')).toEqual([1, 0, 3, 2])
    expect(order(rows, 3, 'ascending')).toEqual([1, 0, 3, 2])
    expect(order(rows, 3, 'descending')).toEqual([0, 3, 1, 2])
  })

  it('are each keyed by their first cell, as text', () => {
    expect(keyOf([12, 1])).toBe('12')
    expect(keyOf(['n12'])).toBe('n12')
    expect(keyOf([null, 1])).toBeUndefined()
    expect(keyOf([])).toBeUndefined()
  })

  it('show a number to four figures, a whole number whole, and true or false in words', () => {
    expect(shownAs(1234.5678, 'number', 'yes', 'no')).toBe('1235')
    expect(shownAs(0.000123456, 'number', 'yes', 'no')).toBe('0.0001235')
    expect(shownAs(2.5, 'number', 'yes', 'no')).toBe('2.5')
    expect(shownAs(1_234_567, 'number', 'yes', 'no')).toBe('1235000')
    expect(shownAs(123456, 'integer', 'yes', 'no')).toBe('123456')
    expect(shownAs(true, 'boolean', 'yes', 'no')).toBe('yes')
    expect(shownAs(false, 'boolean', 'yes', 'no')).toBe('no')
    expect(shownAs('a', 'text', 'yes', 'no')).toBe('a')
    expect(shownAs(null, 'number', 'yes', 'no')).toBe('')
  })
})
