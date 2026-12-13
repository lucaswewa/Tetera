// A recipe edited as a list (P4.09a): every stock recipe into the model and back; its steps in
// running order; each edit a pure function, leaving the recipe it was given as it was; and what
// an edit leaves unfed, marked.
import { describe, expect, it } from 'vitest'
import { recipeOf, STOCK_CATALOGUE, STOCK_RECIPES } from '../../../test/recipes'
import { typesOf } from './ports'
import {
  fed,
  freeId,
  movedStep,
  named,
  ordered,
  parts,
  renamedInput,
  renamedOutput,
  renamedStep,
  summarised,
  unfed,
  withInput,
  withOutput,
  withoutInput,
  withoutOutput,
  withoutStep,
  withParams,
  withStep,
  type Recipe,
} from './recipe'

/** `value`, and all in it, frozen: an edit that changed it would throw. */
function frozen<T>(value: T): T {
  if (typeof value === 'object' && value !== null) {
    Object.values(value).forEach(frozen)
    Object.freeze(value)
  }
  return value
}

/** The same recipe, whatever the order of its nodes and keys. */
const same = (recipe: Recipe) => ({
  ...recipe,
  nodes: [...recipe.nodes].sort((a, b) => a.id.localeCompare(b.id)),
})
const ids = (recipe: Recipe) => recipe.nodes.map(({ id }) => id)

/** Steps that add scalars: `a` from the input, `b` from `a`, `c` from both. */
const ADD = { kind: 'scalar' } as const
const sums = (): Recipe =>
  frozen(
    recipeOf({
      inputs: { x: ADD },
      nodes: [
        { id: 'a', node: 'test.add', params: {}, inputs: { a: 'x', b: 'x' } },
        { id: 'b', node: 'test.add', params: {}, inputs: { a: 'a.sum', b: 'x' } },
        { id: 'c', node: 'test.add', params: {}, inputs: { a: 'a.sum', b: 'b.sum' } },
      ],
      outputs: { total: 'c.sum' },
    }),
  )

describe('a recipe in the model', () => {
  it('takes every stock recipe and gives it back the same recipe, its steps in running order', () => {
    expect(Object.keys(STOCK_RECIPES).sort()).toEqual([
      'crop-and-measure',
      'denoise',
      'denoise-and-colour',
      'live-chain',
      'raw-to-colour',
    ])
    for (const [name, recipe] of Object.entries(STOCK_RECIPES)) {
      const listed = ordered(frozen(recipe))
      expect(same(listed), name).toEqual(same(recipe))
      expect(unfed(listed, STOCK_CATALOGUE), name).toEqual([])
      expect([...typesOf(listed, STOCK_CATALOGUE).keys()], name).toEqual(ids(listed))
      // Already in order, it is the very recipe.
      if (name !== 'crop-and-measure') expect(listed, name).toBe(recipe)
    }
    // Its measure listed before the crop that feeds it: the crop first.
    expect(ids(STOCK_RECIPES['crop-and-measure']!)).toEqual(['measure', 'crop'])
    expect(ids(ordered(STOCK_RECIPES['crop-and-measure']!))).toEqual(['crop', 'measure'])
  })

  it('orders each step after those that feed it, ties as they were, a cycle where it stands', () => {
    const step = (id: string, ...from: string[]) => ({
      id,
      node: 'test.add',
      params: {},
      inputs: Object.fromEntries(from.map((f, i) => [`in${i}`, f])),
    })
    const of = (...nodes: ReturnType<typeof step>[]) =>
      ids(ordered(recipeOf({ nodes, outputs: {} })))
    // A diamond given backwards.
    expect(of(step('d', 'b.o', 'c.o'), step('c', 'a.o'), step('b', 'a.o'), step('a', 'x'))).toEqual(
      ['a', 'c', 'b', 'd'],
    )
    // Inputs, unknown steps and a reference without a port don't hold a step back.
    expect(of(step('b', 'a'), step('a', 'nowhere.o'))).toEqual(['b', 'a'])
    // A cycle, `p` ↔ `q`, and what it feeds: set down in the recipe's order.
    expect(of(step('r', 'q.o'), step('p', 'q.o'), step('q', 'p.o'), step('s', 'x'))).toEqual([
      's',
      'r',
      'p',
      'q',
    ])
    // A step feeding itself.
    expect(of(step('a', 'a.o'))).toEqual(['a'])
    // Two steps of one id, as an edit may leave them: a reference is to the first.
    expect(of(step('b', 'a.o'), step('a', 'x'), step('a', 'y'))).toEqual(['a', 'b', 'a'])
  })

  it('edits by pure functions, each leaving the recipe it was given as it was', () => {
    const r = sums()
    // Inputs: added, retyped, renamed with what uses them following, and removed.
    expect(withInput(r, 'y', ADD).inputs).toEqual({ x: ADD, y: ADD })
    expect(withInput(r, 'x', { kind: 'table' }).inputs).toEqual({ x: { kind: 'table' } })
    const moved = renamedInput(r, 'x', 'seed')
    expect(moved.inputs).toEqual({ seed: ADD })
    expect(moved.nodes.map(({ inputs }) => inputs)).toEqual([
      { a: 'seed', b: 'seed' },
      { a: 'a.sum', b: 'seed' },
      { a: 'a.sum', b: 'b.sum' },
    ])
    expect(moved.outputs).toBe(r.outputs)
    expect(moved.nodes[2]).toBe(r.nodes[2])
    expect(renamedInput(r, 'nothing', 'y')).toBe(r)
    expect(renamedInput(r, 'x', 'x')).toBe(r)
    expect(withoutInput(r, 'x').inputs).toEqual({})
    // Steps: added with a free id, after another or at the end.
    const added = withStep(r, 'test.add', 'a')
    expect(ids(added)).toEqual(['a', 'add', 'b', 'c'])
    expect(added.nodes[1]).toEqual({ id: 'add', node: 'test.add', params: {}, inputs: {} })
    expect(ids(withStep(withStep(r, 'tetera.crop'), 'tetera.crop'))).toEqual([
      'a',
      'b',
      'c',
      'crop',
      'crop_2',
    ])
    expect(ids(withStep(r, 'tetera.crop', 'nowhere'))).toEqual(['a', 'b', 'c', 'crop'])
    // Given parameters, fed and unfed.
    const given = withParams(r, 'b', { offset: 2 })
    expect(given.nodes[1]!.params).toEqual({ offset: 2 })
    expect(withParams(given, 'b', { offset: 2 })).toBe(given)
    expect(fed(r, 'b', 'b', 'a.sum').nodes[1]!.inputs).toEqual({ a: 'a.sum', b: 'a.sum' })
    expect(fed(r, 'b', 'a', undefined).nodes[1]!.inputs).toStrictEqual({ b: 'x' })
    expect(fed(r, 'nowhere', 'a', 'x')).toBe(r)
    expect(withParams(r, 'nowhere', {})).toBe(r)
    // Renamed, what uses it following, and only that.
    const cut = renamedStep(r, 'a', 'cut')
    expect(ids(cut)).toEqual(['cut', 'b', 'c'])
    expect(cut.nodes.map(({ inputs }) => inputs)).toEqual([
      { a: 'x', b: 'x' },
      { a: 'cut.sum', b: 'x' },
      { a: 'cut.sum', b: 'b.sum' },
    ])
    expect(renamedStep(r, 'c', 'end').outputs).toEqual({ total: 'end.sum' })
    expect(renamedStep(r, 'a', 'a')).toBe(r)
    expect(renamedStep(r, 'nowhere', 'z')).toBe(r)
    // A step with an input's name, as an edit may leave it: the input's references stay.
    const clash = withStep(r, 'test.add')
    const both = renamedStep(fed(clash, 'add', 'a', 'x'), 'add', 'x')
    expect(renamedStep(both, 'x', 'y').nodes.at(-1)!.inputs).toEqual({ a: 'x' })
    // Moved one place, and not past either end; removed.
    expect(ids(movedStep(r, 'b', 1))).toEqual(['a', 'c', 'b'])
    expect(ids(movedStep(r, 'b', -1))).toEqual(['b', 'a', 'c'])
    expect(movedStep(r, 'a', -1)).toBe(r)
    expect(movedStep(r, 'c', 1)).toBe(r)
    expect(movedStep(r, 'nowhere', 1)).toBe(r)
    expect(ids(withoutStep(r, 'b'))).toEqual(['a', 'c'])
    // Outputs: added, fed anew, renamed and removed.
    expect(withOutput(r, 'half', 'b.sum').outputs).toEqual({ total: 'c.sum', half: 'b.sum' })
    expect(withOutput(r, 'total', 'b.sum').outputs.total).toBe('b.sum')
    const two = withOutput(r, 'half', 'b.sum')
    expect(renamedOutput(two, 'total', 'sum').outputs).toEqual({ sum: 'c.sum', half: 'b.sum' })
    expect(Object.keys(renamedOutput(two, 'total', 'sum').outputs)).toEqual(['sum', 'half'])
    expect(renamedOutput(r, 'none', 'sum')).toBe(r)
    expect(renamedOutput(r, 'total', 'total')).toBe(r)
    expect(withoutOutput(two, 'total').outputs).toEqual({ half: 'b.sum' })
    // Its name and summary.
    expect(named(r, 'sums').name).toBe('sums')
    expect(named(r, r.name)).toBe(r)
    expect(summarised(r, 'Adds.').summary).toBe('Adds.')
    expect(summarised(r, r.summary ?? '')).toBe(r)
    expect(summarised({ ...r, summary: undefined }, '').summary).toBeUndefined()
    // And through it all, the recipe given is the one it was.
    expect(r).toEqual(sums())
  })

  it('gives a new step an id no step or input has', () => {
    const r = recipeOf({
      inputs: { crop: { kind: 'raw' } },
      nodes: [{ id: 'crop_2', node: 'tetera.crop', params: {}, inputs: {} }],
      outputs: {},
    })
    expect(freeId(r, 'tetera.crop')).toBe('crop_3')
    expect(freeId(r, 'tetera.statistics')).toBe('statistics')
    expect(freeId(r, '')).toBe('step')
  })

  it('splits a reference at its first dot, as the server does', () => {
    expect(parts('frame')).toEqual({ from: 'frame' })
    expect(parts('crop.image')).toEqual({ from: 'crop', port: 'image' })
    expect(parts('a.b.c')).toEqual({ from: 'a', port: 'b.c' })
  })
})

describe('what an edit leaves unfed', () => {
  const catalogue = [
    ...STOCK_CATALOGUE,
    {
      ...STOCK_CATALOGUE.find(({ id }) => id === 'tetera.dark')!,
      id: 'test.add',
      inputs: [
        { name: 'a', type: ADD, summary: 'a' },
        { name: 'b', type: ADD, summary: 'b' },
      ],
      outputs: [{ name: 'sum', type: ADD, summary: 'sum' }],
    },
  ]

  it('is marked at its port or output: nothing, gone, or from a later step', () => {
    const r = sums()
    expect(unfed(r, catalogue)).toEqual([])
    expect(unfed(fed(r, 'a', 'b', undefined), catalogue)).toEqual([
      { place: { kind: 'port', node: 'a', port: 'b' }, why: 'nothing' },
    ])
    // The input removed: what used it, gone.
    expect(unfed(withoutInput(r, 'x'), catalogue)).toEqual([
      { place: { kind: 'port', node: 'a', port: 'a' }, why: 'gone' },
      { place: { kind: 'port', node: 'a', port: 'b' }, why: 'gone' },
      { place: { kind: 'port', node: 'b', port: 'b' }, why: 'gone' },
    ])
    // An output from an input: the server's outputs come from steps.
    expect(unfed(withOutput(r, 'o', 'x'), catalogue)).toEqual([
      { place: { kind: 'output', name: 'o' }, why: 'gone' },
    ])
    // An input renamed: an output from it stays as it was.
    expect(renamedInput(withOutput(r, 'o', 'x'), 'x', 'y').outputs.o).toBe('x')
    // A step removed, or moved above what feeds it.
    expect(unfed(withoutStep(r, 'b'), catalogue)).toEqual([
      { place: { kind: 'port', node: 'c', port: 'b' }, why: 'gone' },
    ])
    expect(unfed(movedStep(r, 'c', -1), catalogue)).toEqual([
      { place: { kind: 'port', node: 'c', port: 'b' }, why: 'later' },
    ])
    // Itself; a port its source hasn't; an output from what isn't there.
    expect(unfed(fed(r, 'a', 'a', 'a.sum'), catalogue)[0]).toEqual({
      place: { kind: 'port', node: 'a', port: 'a' },
      why: 'later',
    })
    expect(unfed(fed(r, 'b', 'a', 'a.total'), catalogue)[0]?.why).toBe('gone')
    expect(unfed(withOutput(r, 'o', 'gone.sum'), catalogue)).toEqual([
      { place: { kind: 'output', name: 'o' }, why: 'gone' },
    ])
    // A step of a node the catalogue hasn't is the check's to tell.
    expect(unfed(withStep(r, 'test.nothing'), catalogue)).toEqual([])
  })
})
