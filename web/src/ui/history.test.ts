// The history of what is edited as a whole (P4.09a, P4.10d‴): undone and redone, a new edit
// forgetting what was undone, an edit that changes nothing not one, a hundred edits deep, and
// whatever is kept in it, a value that is falsy too.
import { describe, expect, it } from 'vitest'
import { begun, DEPTH, did, redone, undone } from './history'

interface Named {
  readonly name: string
}
const start: Named = { name: 'r' }
const named = (_: Named, name: string): Named => ({ name })

describe('a history', () => {
  it('undoes and redoes, and a new edit forgets what was undone', () => {
    let h = begun(start)
    expect(undone(h)).toBe(h)
    expect(redone(h)).toBe(h)
    h = did(h, (r) => named(r, 'one'))
    h = did(h, (r) => named(r, 'two'))
    expect(h.now.name).toBe('two')
    h = undone(h)
    expect([h.now.name, h.future.map(({ name }) => name)]).toEqual(['one', ['two']])
    h = undone(h)
    expect(h.now).toBe(start)
    h = redone(h)
    expect(h.now.name).toBe('one')
    h = did(h, (r) => named(r, 'three'))
    expect([h.past.map(({ name }) => name), h.now.name, h.future]).toEqual([
      ['r', 'one'],
      'three',
      [],
    ])
  })

  it('takes no step for an edit that changes nothing', () => {
    const h = did(begun(start), (r) => named(r, 'one'))
    expect(did(h, (r) => r)).toBe(h)
  })

  it('reaches a hundred edits back, and no further', () => {
    expect(DEPTH).toBe(100)
    let h = begun(start)
    for (let i = 1; i <= DEPTH + 5; i++) h = did(h, (r) => named(r, `${i}`))
    expect(h.past).toHaveLength(DEPTH)
    for (let i = 0; i < DEPTH + 5; i++) h = undone(h)
    expect(h.now.name).toBe('5')
    expect(h.future).toHaveLength(DEPTH)
    for (let i = 0; i < DEPTH + 5; i++) h = redone(h)
    expect(h.now.name).toBe(`${DEPTH + 5}`)
    expect(h.past).toHaveLength(DEPTH)
  })

  it('undoes back to a value that is falsy, and redoes from it', () => {
    let h = did(begun<number | undefined>(undefined), () => 0)
    h = did(h, () => 1)
    h = undone(undone(h))
    expect([h.now, h.past, h.future]).toEqual([undefined, [], [0, 1]])
    h = redone(h)
    expect([h.now, h.past, h.future]).toEqual([0, [undefined], [1]])
  })
})
