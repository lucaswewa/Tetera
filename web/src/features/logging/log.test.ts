// The log's model (P4.11c): the filters as the server's search applies them, and what a search
// sends; where a gap begins; and the records kept in order, each once, counted by level, the
// oldest let go past the most kept, a hundred thousand of them quickly.
import { describe, expect, it } from 'vitest'
import { entry } from '../../../test/logs'
import { Book, EVERYTHING, KEPT, leavesGap, matches, searchInput, type Filters } from './log'

const record = entry(1, 'The Disk is FULL', 'warn', 'tetera_api::store', {
  objective: '10x',
}).record
const asking = (filters: Partial<Filters>) => matches({ ...EVERYTHING, ...filters }, record)

describe('the filters', () => {
  it('ask for every record when empty, or only spaces', () => {
    expect(asking({})).toBe(true)
    expect(asking({ target: '  ', text: ' ' })).toBe(true)
  })

  it('ask for a level and those above it', () => {
    expect(['trace', 'debug', 'info', 'warn'].map((level) => asking({ level } as Filters))).toEqual(
      [true, true, true, true],
    )
    expect(asking({ level: 'error' })).toBe(false)
    expect(asking({ level: 'critical' })).toBe(false)
  })

  it('ask for a target, and the modules inside it, but no other that begins as it does', () => {
    expect(asking({ target: 'tetera_api::store' })).toBe(true)
    expect(asking({ target: 'tetera_api' })).toBe(true)
    expect(asking({ target: ' tetera_api ' })).toBe(true)
    expect(asking({ target: 'tetera' })).toBe(false)
    expect(asking({ target: 'tetera_api::st' })).toBe(false)
    expect(asking({ target: 'tetera_api::store::disk' })).toBe(false)
  })

  it("ask for text in the message, a field's name or its value, whatever its case", () => {
    expect(asking({ text: 'disk is full' })).toBe(true)
    expect(asking({ text: 'OBJECT' })).toBe(true)
    expect(asking({ text: '10X' })).toBe(true)
    expect(asking({ text: ' full ' })).toBe(true)
    expect(asking({ text: 'empty' })).toBe(false)
    expect(matches({ ...EVERYTHING, text: 'x' }, entry(2, 'nothing').record)).toBe(false)
  })

  it('send only what asks for something, without its spaces, and what else is asked', () => {
    expect(searchInput(EVERYTHING, { limit: 10 })).toEqual({ limit: 10 })
    expect(
      searchInput(
        { level: 'warn', target: ' tetera_api ', text: ' full ' },
        { limit: 5, after_seq: 9 },
      ),
    ).toEqual({ level: 'warn', target: 'tetera_api', text: 'full', limit: 5, after_seq: 9 })
  })
})

it('finds a gap: a record that skips one after the last accounted for, once that is known', () => {
  expect(leavesGap(undefined, 9)).toBe(false)
  expect(leavesGap(5, 6)).toBe(false)
  expect(leavesGap(5, 7)).toBe(true)
  expect(leavesGap(5, 5)).toBe(false)
  expect(leavesGap(5, 2)).toBe(false)
})

describe('the records kept', () => {
  const seqs = (book: Book) => book.entries.map((one) => one.seq)

  it('are in the order of their numbers, each once, however they come', () => {
    const book = new Book()
    expect(book.last).toBeUndefined()
    expect(book.add([entry(3), entry(5)])).toBe(2)
    expect(book.add([entry(4), entry(1), entry(5), entry(3), entry(9)])).toBe(3)
    expect(seqs(book)).toEqual([1, 3, 4, 5, 9])
    expect(book.last).toBe(9)
    expect(book.add([entry(2), entry(2)])).toBe(1)
    expect(seqs(book)).toEqual([1, 2, 3, 4, 5, 9])
  })

  it('are counted by level, as they come and go', () => {
    const book = new Book(3)
    book.add([entry(1, 'a', 'info'), entry(2, 'b', 'warn'), entry(3, 'c', 'error')])
    expect(book.counts).toEqual({ trace: 0, debug: 0, info: 1, warn: 1, error: 1, critical: 0 })
    // Past the most kept, the oldest go, and their counts with them.
    book.add([entry(4, 'd', 'critical'), entry(5, 'e', 'warn')])
    expect(seqs(book)).toEqual([3, 4, 5])
    expect(book.counts).toEqual({ trace: 0, debug: 0, info: 0, warn: 1, error: 1, critical: 1 })
    // One again isn't counted again.
    book.add([entry(5, 'e', 'warn')])
    expect(book.counts.warn).toBe(1)
    book.clear()
    expect(book.entries).toEqual([])
    expect(book.counts).toEqual({ trace: 0, debug: 0, info: 0, warn: 0, error: 0, critical: 0 })
  })

  it('are a hundred thousand at most, taken a record at a time quickly', () => {
    const book = new Book()
    expect(book.most).toBe(KEPT)
    const started = performance.now()
    for (let seq = 1; seq <= KEPT + 500; seq += 1) book.add([entry(seq)])
    expect(performance.now() - started).toBeLessThan(2_000)
    expect(book.entries).toHaveLength(KEPT)
    expect(book.entries[0]!.seq).toBe(501)
    expect(book.counts.info).toBe(KEPT)
    // One missed, put in its place among them.
    book.add([entry(50_000.5)])
    expect(book.entries[49_499]!.seq).toBe(50_000.5)
    expect(book.entries).toHaveLength(KEPT)
  })
})
