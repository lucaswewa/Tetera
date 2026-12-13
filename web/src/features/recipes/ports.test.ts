// What may feed what in a recipe (P4.09a): types as the server's `accepts` and `following` decide
// them; each step's outputs' types, known as far as its sources' are; and the types' filter, the
// sources a step's input may take.
import { describe, expect, it } from 'vitest'
import { entry, recipeOf, STOCK_CATALOGUE, STOCK_RECIPES } from '../../../test/recipes'
import {
  accepts,
  entryOf,
  following,
  isConcrete,
  outputSources,
  sourcesFor,
  typesOf,
  type Catalogue,
} from './ports'
import { fed, movedStep, ordered, withStep, type PortType, type Recipe } from './recipe'

const RGB16: PortType = { kind: 'image', channels: 3, sample: 'u16' }
const RGB8: PortType = { kind: 'image', channels: 3, sample: 'u8' }
const GREY8: PortType = { kind: 'image', channels: 1, sample: 'u8' }
const references = (all: readonly { reference: string }[]) => all.map(({ reference }) => reference)

describe('a port’s type', () => {
  it('takes what the server’s would: an image’s channels and samples left open take any', () => {
    expect(accepts({ kind: 'image' }, RGB16)).toBe(true)
    expect(accepts({ kind: 'image', sample: 'u16' }, RGB16)).toBe(true)
    expect(accepts({ kind: 'image', sample: 'u8' }, RGB16)).toBe(false)
    expect(accepts({ kind: 'image', channels: 1 }, RGB16)).toBe(false)
    expect(accepts({ kind: 'image', channels: 3, sample: 'u8' }, RGB8)).toBe(true)
    expect(accepts({ kind: 'image', channels: null, sample: null }, GREY8)).toBe(true)
    expect(accepts({ kind: 'raw' }, { kind: 'raw' })).toBe(true)
    expect(accepts({ kind: 'raw' }, RGB16)).toBe(false)
    expect(accepts({ kind: 'scalar' }, { kind: 'table' })).toBe(false)
    expect(accepts({ kind: 'encoded', format: 'jpeg' }, { kind: 'encoded', format: 'jpeg' })).toBe(
      true,
    )
    // A value whose type is open isn't taken where the port asks for what it leaves open.
    expect(accepts({ kind: 'image', sample: 'u8' }, { kind: 'image', channels: 1 })).toBe(false)
  })

  it('follows its input for what it leaves open, and is concrete only when it leaves nothing', () => {
    expect(following({ kind: 'image', sample: 'u8' }, RGB16)).toEqual(RGB8)
    expect(following({ kind: 'image' }, GREY8)).toEqual(GREY8)
    expect(following({ kind: 'image', channels: 1 }, RGB16)).toEqual({ ...GREY8, sample: 'u16' })
    expect(following({ kind: 'table' }, RGB16)).toEqual({ kind: 'table' })
    expect(following({ kind: 'image', sample: 'u8' }, { kind: 'raw' })).toEqual({
      kind: 'image',
      sample: 'u8',
    })
    expect(isConcrete(RGB16)).toBe(true)
    expect(isConcrete({ kind: 'image', sample: 'u8' })).toBe(false)
    expect(isConcrete({ kind: 'image', channels: 1, sample: null })).toBe(false)
    expect(isConcrete({ kind: 'raw' })).toBe(true)
  })

  it('is its node’s, at the version asked for, or the latest', () => {
    const catalogue: Catalogue = [
      entry('test.n', [], [], 1),
      entry('test.n', [], [], 3),
      entry('test.n', [], [], 2),
    ]
    expect(entryOf(catalogue, { node: 'test.n' })?.version).toBe(3)
    expect(entryOf(catalogue, { node: 'test.n', version: 2 })?.version).toBe(2)
    expect(entryOf(catalogue, { node: 'test.n', version: 4 })).toBeUndefined()
    expect(entryOf(catalogue, { node: 'test.m' })).toBeUndefined()
  })
})

describe('a recipe’s types', () => {
  const crop = () => ordered(STOCK_RECIPES['crop-and-measure']!)

  it('are known for each step whose inputs are fed from above by what they take', () => {
    expect(Object.fromEntries(typesOf(crop(), STOCK_CATALOGUE))).toEqual({
      crop: [RGB16],
      measure: [{ kind: 'table' }],
    })
    const live = typesOf(STOCK_RECIPES['live-chain']!, STOCK_CATALOGUE)
    expect(live.get('rgb')).toEqual([RGB16])
    expect(live.get('colour')).toEqual([RGB8])
    expect(live.get('jpeg')).toEqual([{ kind: 'encoded', format: 'jpeg' }])
    // An input unfed, or fed what it doesn't take: unknown, and so is what it feeds.
    expect([...typesOf(fed(crop(), 'crop', 'image', undefined), STOCK_CATALOGUE).keys()]).toEqual(
      [],
    )
    const wrong: Recipe = { ...crop(), inputs: { frame: { kind: 'raw' } } }
    expect([...typesOf(wrong, STOCK_CATALOGUE).keys()]).toEqual([])
    // Fed from below: unknown in a list.
    expect([...typesOf(STOCK_RECIPES['crop-and-measure']!, STOCK_CATALOGUE).keys()]).toEqual([
      'crop',
    ])
  })

  it('filter what a step’s input is offered: inputs and earlier outputs of a type it takes', () => {
    // A JPEG after the live chain's colour: only the 8-bit image, not the raws or the 16-bit ones.
    const live = withStep(STOCK_RECIPES['live-chain']!, 'tetera.jpeg', 'colour')
    expect(references(sourcesFor(live, STOCK_CATALOGUE, 'jpeg_2', 'image'))).toEqual([
      'colour.image',
    ])
    // A statistics step after the crop: the frame, and the crop's image.
    const measured = withStep(crop(), 'tetera.statistics', 'crop')
    expect(sourcesFor(measured, STOCK_CATALOGUE, 'statistics', 'image')).toEqual([
      { reference: 'frame', type: RGB16 },
      { reference: 'crop.image', type: RGB16 },
    ])
    // At the top, the inputs alone; an input that leaves its type open, not even it.
    const first = withStep({ ...crop(), nodes: [] }, 'tetera.statistics')
    expect(references(sourcesFor(first, STOCK_CATALOGUE, 'statistics', 'image'))).toEqual(['frame'])
    const open = recipeOf({
      inputs: { f: { kind: 'image', sample: 'u8' } },
      nodes: first.nodes,
      outputs: {},
    })
    expect(sourcesFor(open, STOCK_CATALOGUE, 'statistics', 'image')).toEqual([])
    // A demosaic takes a raw: the denoise's image isn't one.
    const raw = withStep(STOCK_RECIPES.denoise!, 'tetera.demosaic', 'show')
    expect(sourcesFor(raw, STOCK_CATALOGUE, 'demosaic', 'raw')).toEqual([])
    // A later step's outputs aren't offered, though their types are known.
    const above = movedStep(
      movedStep(withStep(crop(), 'tetera.statistics'), 'statistics', -1),
      'statistics',
      -1,
    )
    expect(references(sourcesFor(above, STOCK_CATALOGUE, 'statistics', 'image'))).toEqual(['frame'])
    // No such step, or port.
    expect(sourcesFor(measured, STOCK_CATALOGUE, 'nowhere', 'image')).toEqual([])
    expect(sourcesFor(measured, STOCK_CATALOGUE, 'statistics', 'nothing')).toEqual([])
  })

  it('are the first’s, of two steps with one id, as a reference is to the first', () => {
    const twice = recipeOf({
      inputs: { frame: RGB16 },
      nodes: [
        { id: 'a', node: 'tetera.crop', params: {}, inputs: { image: 'frame' } },
        { id: 'a', node: 'tetera.statistics', params: {}, inputs: { image: 'a.image' } },
      ],
      outputs: {},
    })
    expect(Object.fromEntries(typesOf(twice, STOCK_CATALOGUE))).toEqual({ a: [RGB16] })
  })

  it('offer the outputs every step’s known output, of any type', () => {
    expect(references(outputSources(crop(), STOCK_CATALOGUE))).toEqual([
      'crop.image',
      'measure.table',
    ])
  })
})
