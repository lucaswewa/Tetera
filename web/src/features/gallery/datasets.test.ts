// The Gallery's search, its sorts, and its grid's moves, with no page.
import { describe, expect, it } from 'vitest'
import { datasetOf } from '../../../test/gallery'
import { found, moved, type Dataset, type Sort } from './datasets'

const KINDS: Record<string, string> = { capture: 'Capture', scan: 'Scan' }
const kind = (one: Dataset) => KINDS[one.kind] ?? one.kind

describe('the datasets searched', () => {
  const all = [
    datasetOf('p', 'Liver 10', { kind: 'scan', bytes: 30 }),
    datasetOf('p', 'skin', { bytes: 10 }),
    datasetOf('p', 'liver 9', { bytes: 30 }),
    datasetOf('p', 'Éosin', { kind: 'org.example.spiral', bytes: 20 }),
  ]
  const names = (search: string, sort: Sort = 'newest') =>
    found(all, search, sort, kind).map(({ name }) => name)

  it('are those with every word in their name or kind, in any case', () => {
    const every = all.map(({ name }) => name)
    expect(names('')).toEqual(every)
    expect(names('  ')).toEqual(every)
    expect(names('LIVER')).toEqual(['Liver 10', 'liver 9'])
    expect(names('capture')).toEqual(['skin', 'liver 9'])
    expect(names(' liver  scan ')).toEqual(['Liver 10'])
    expect(names('spiral')).toEqual(['Éosin'])
    expect(names('iver k')).toEqual([])
  })

  it('are the newest first as the server lists them, or by name or size', () => {
    expect(names('', 'name')).toEqual(['Éosin', 'liver 9', 'Liver 10', 'skin'])
    expect(names('', 'size')).toEqual(['Liver 10', 'liver 9', 'Éosin', 'skin'])
    expect(names('', 'newest')[0]).toBe('Liver 10')
    expect(names('liver', 'name')).toEqual(['liver 9', 'Liver 10'])
  })
})

describe("the grid's moves", () => {
  // Eight cards, three to a row: 0 1 2, 3 4 5, 6 7.
  const from = (at: number) => (key: string) => moved(key, at, 8, 3)

  it('go along a row and on to the next, and up and down a column', () => {
    const middle = from(4)
    const keys = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End']
    expect(keys.map(middle)).toEqual([3, 5, 1, 7, 0, 7])
    expect(from(2)('ArrowRight')).toBe(3)
    expect(from(3)('ArrowLeft')).toBe(2)
  })

  it('stay where there is no card, but go down into a short last row', () => {
    expect(from(0)('ArrowLeft')).toBe(0)
    expect(from(1)('ArrowUp')).toBe(1)
    expect(from(7)('ArrowRight')).toBe(7)
    expect(from(6)('ArrowDown')).toBe(6)
    expect(from(5)('ArrowDown')).toBe(7)
  })

  it('are no other key’s', () => {
    for (const key of ['Enter', 'a', 'Tab', 'PageDown']) expect(from(4)(key)).toBeUndefined()
  })
})
