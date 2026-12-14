// What the page keeps (P4.10c): within its budget, the one used least lately let go first; one
// larger than the budget not kept; one kept again by its key replacing what was.
import { describe, expect, it } from 'vitest'
import { BUDGET, Kept } from './cache'

describe('what the page keeps', () => {
  it('is 256 MiB at most by default', () => {
    expect(BUDGET).toBe(268_435_456)
    expect(new Kept().budget).toBe(BUDGET)
  })

  it('keeps each by its key, and counts their bytes', () => {
    const kept = new Kept<string>(100)
    expect(kept.put('a', 'A', 30)).toBe(true)
    expect(kept.put('b', 'B', 50)).toBe(true)
    expect([kept.get('a'), kept.get('b'), kept.get('c')]).toEqual(['A', 'B', undefined])
    expect([kept.used, kept.size]).toEqual([80, 2])
  })

  it('lets go of the one used least lately for one that would not fit', () => {
    const kept = new Kept<string>(100)
    kept.put('a', 'A', 40)
    kept.put('b', 'B', 40)
    // `a` used since `b` was kept: `b` is the one used least lately.
    kept.get('a')
    kept.put('c', 'C', 40)
    expect([kept.get('a'), kept.get('b'), kept.get('c')]).toEqual(['A', undefined, 'C'])
    expect(kept.used).toBe(80)
    // Room for one more of 20, exactly, with nothing let go.
    kept.put('d', 'D', 20)
    expect([kept.used, kept.size]).toEqual([100, 3])
    // One of 70 lets go of the two used least lately, `a` and `c`, but `d` stays.
    kept.get('d')
    kept.put('e', 'E', 70)
    expect([kept.get('a'), kept.get('c'), kept.get('d'), kept.get('e')]).toEqual([
      undefined,
      undefined,
      'D',
      'E',
    ])
    expect(kept.used).toBe(90)
  })

  it('stays within its budget however much is put', () => {
    const kept = new Kept<number>(1_000)
    for (let k = 0; k < 500; k++) {
      kept.put(String(k), k, 1 + ((k * 37) % 300))
      expect(kept.used).toBeLessThanOrEqual(1_000)
    }
    expect(kept.get('499')).toBe(499)
  })

  it("doesn't keep one larger than its budget, nor let go of anything for it", () => {
    const kept = new Kept<string>(100)
    kept.put('a', 'A', 60)
    expect(kept.put('big', 'BIG', 101)).toBe(false)
    expect([kept.get('a'), kept.get('big'), kept.used]).toEqual(['A', undefined, 60])
    expect(kept.put('whole', 'W', 100)).toBe(true)
    expect([kept.get('a'), kept.get('whole'), kept.used]).toEqual([undefined, 'W', 100])
  })

  it('counts what is kept again by its key once, and keeps it as the one used last', () => {
    const kept = new Kept<string>(100)
    kept.put('a', 'A', 30)
    kept.put('b', 'B', 30)
    kept.put('a', 'A2', 30)
    expect([kept.used, kept.size]).toEqual([60, 2])
    // `b` is now the one used least lately.
    kept.put('c', 'C', 50)
    expect([kept.get('a'), kept.get('b'), kept.get('c')]).toEqual(['A2', undefined, 'C'])
  })

  it('replaces what was kept by a key, and lets go of one when asked', () => {
    const kept = new Kept<string>(100)
    kept.put('a', 'A', 60)
    kept.put('a', 'A2', 70)
    expect([kept.get('a'), kept.used, kept.size]).toEqual(['A2', 70, 1])
    kept.drop('a')
    kept.drop('a')
    expect([kept.get('a'), kept.used, kept.size]).toEqual([undefined, 0, 0])
  })
})
