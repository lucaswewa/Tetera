// A recipe's history (P4.09a): undone and redone, a new edit forgetting what was undone, an edit
// that changes nothing not one, and a hundred recipes deep.
import { describe, expect, it } from 'vitest'
import { recipeOf } from '../../../test/recipes'
import { begun, DEPTH, did, redone, undone } from './history'
import { named } from './recipe'

const start = recipeOf({ nodes: [], outputs: {} })

describe('a recipe’s history', () => {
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

  it('reaches a hundred recipes back, and no further', () => {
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
})
