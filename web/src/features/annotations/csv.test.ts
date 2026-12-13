// P4.10a: a table's rows as CSV, against the rows, as the store writes them.
import { describe, expect, it } from 'vitest'
import { csv } from './csv'

describe('a table as CSV', () => {
  it('is its names, then a line for each row, each ended by CR LF', () => {
    const text = csv(
      ['shape', 'area µm²', 'count'],
      [
        ['a', 1.5, 2],
        ['b', 0.25, null],
      ],
    )
    expect(text).toBe('shape,area µm²,count\r\na,1.5,2\r\nb,0.25,\r\n')
  })

  it('quotes what must be, its quotes doubled, and empty text', () => {
    const text = csv(['label'], [['a, b'], ['say "hi"'], ['two\nlines'], [''], [undefined], [true]])
    expect(text).toBe('label\r\n"a, b"\r\n"say ""hi"""\r\n"two\nlines"\r\n""\r\n\r\ntrue\r\n')
  })

  it('is its names alone for no rows', () => {
    expect(csv(['a', 'b'], [])).toBe('a,b\r\n')
  })
})
