// Two runs compared, and what has changed in a recipe since it ran (P4.09b′): exactly the paths
// that differ, nested parameters by their path, a list's parts by place.
import { describe, expect, it } from 'vitest'
import { changes, differences, leaves } from './compare'
import type { Recipe } from './recipe'
import type { Provenance } from './runs'

const MEASURED: Recipe = {
  name: 'measured',
  inputs: { raw: { kind: 'raw' } },
  nodes: [
    { id: 'rgb', node: 'tetera.demosaic', params: {}, inputs: { raw: 'raw' } },
    {
      id: 'show',
      node: 'tetera.display',
      params: { levels: [{ black: 0, white: 4095 }], curve: 'srgb' },
      inputs: { image: 'rgb.image' },
    },
    { id: 'stats', node: 'tetera.statistics', params: {}, inputs: { image: 'show.image' } },
  ],
  outputs: { image: 'show.image', table: 'stats.table' },
}

/** Step `i`'s parameters in `recipe`, to be changed. */
const params = (recipe: Recipe, i: number) =>
  (recipe.nodes[i]!.params ??= {}) as Record<string, unknown>

/** `recipe` with `change` made to a copy of it. */
const edited = (recipe: Recipe, change: (copy: Recipe) => void): Recipe => {
  const copy = structuredClone(recipe)
  change(copy)
  return copy
}

/** A run of `recipe`, as the server gives its provenance: its versions filled in. */
const ran = (recipe: Recipe, given: Partial<Provenance> = {}): Provenance => ({
  recipe: { ...recipe, nodes: recipe.nodes.map((one) => ({ version: 1, ...one })) },
  nodes: recipe.nodes.map(({ id, node }) => ({ id, node, version: 1 })),
  inputs: { dataset: 'id-first', calibration: null, given: { raw: 'frames' } },
  tetera: '0.1.0',
  backend: 'cuda',
  tiles: null,
  key: 'k',
  ...given,
})

const paths = (found: { path: string[] }[]) => found.map(({ path }) => path.join('.'))

describe('a value to its leaves', () => {
  it('names nested objects’ parts and lists’ by place, and an empty one as itself', () => {
    const got = leaves({ levels: [{ black: 0, white: 4095 }], curve: 'srgb', none: {}, no: [] }, [
      'show',
    ])
    expect([...got.values()].map(({ path, text }) => [path.join('.'), text])).toEqual([
      ['show.levels.0.black', '0'],
      ['show.levels.0.white', '4095'],
      ['show.curve', '"srgb"'],
      ['show.none', '{}'],
      ['show.no', '[]'],
    ])
  })

  it('takes null as a value, and a leaf with no path', () => {
    expect([...leaves(null, ['x']).values()]).toEqual([{ path: ['x'], text: 'null' }])
    expect([...leaves(3, []).values()]).toEqual([{ path: [], text: '3' }])
  })
})

describe('two runs compared', () => {
  it('finds nothing between two runs of one recipe', () => {
    expect(differences(ran(MEASURED), ran(MEASURED, { key: 'other' }))).toEqual([])
  })

  it('names exactly the nested parameter that differs, with each value', () => {
    const brighter = edited(MEASURED, (r) => (params(r, 1).levels = [{ black: 0, white: 2047 }]))
    expect(differences(ran(MEASURED), ran(brighter))).toEqual([
      { path: ['show', 'parameters', 'levels', '0', 'white'], a: '4095', b: '2047' },
    ])
  })

  it('names a parameter given in one and not the other, and a list grown', () => {
    const two = edited(MEASURED, (r) => {
      params(r, 1).levels = [
        { black: 0, white: 4095 },
        { black: 10, white: 100 },
      ]
      r.nodes[0]!.params = { pattern: 'rggb' }
    })
    expect(differences(ran(MEASURED), ran(two))).toEqual([
      { path: ['rgb', 'parameters', 'pattern'], a: undefined, b: '"rggb"' },
      { path: ['show', 'parameters', 'levels', '1', 'black'], a: undefined, b: '10' },
      { path: ['show', 'parameters', 'levels', '1', 'white'], a: undefined, b: '100' },
    ])
  })

  it('names a parameter that became a list or an object: its value, and its parts', () => {
    const other = edited(MEASURED, (r) => (params(r, 1).curve = { gamma: 2.2 }))
    expect(differences(ran(MEASURED), ran(other))).toEqual([
      { path: ['show', 'parameters', 'curve'], a: '"srgb"', b: undefined },
      { path: ['show', 'parameters', 'curve', 'gamma'], a: undefined, b: '2.2' },
    ])
  })

  it('names a step added or gone, its node, its version, and what feeds its inputs', () => {
    const other = edited(MEASURED, (r) => {
      r.nodes[2] = {
        id: 'stats',
        node: 'tetera.statistics',
        params: {},
        inputs: { image: 'rgb.image' },
      }
      r.nodes.push({
        id: 'crop',
        node: 'tetera.crop',
        params: { x: 1 },
        inputs: { image: 'rgb.image' },
      })
    })
    const later = ran(other, {
      nodes: [
        { id: 'rgb', node: 'tetera.demosaic', version: 2 },
        { id: 'show', node: 'tetera.display', version: 1 },
        { id: 'stats', node: 'tetera.statistics', version: 1 },
        { id: 'crop', node: 'tetera.crop', version: 1 },
      ],
    })
    expect(paths(differences(ran(MEASURED), later))).toEqual([
      'rgb.version',
      'stats.inputs.image',
      'crop.node',
      'crop.version',
      'crop.parameters.x',
      'crop.inputs.image',
    ])
  })

  it('takes the version that ran over the recipe’s, and leaves out one unsaid', () => {
    // Not among those that ran, the recipe's is taken.
    expect(differences(ran(MEASURED), ran(MEASURED, { nodes: [] }))).toEqual([])
    const unsaid = ran(MEASURED, { nodes: [] })
    unsaid.recipe.nodes.forEach((one) => delete one.version)
    unsaid.recipe.nodes[0]!.version = null
    expect(differences(ran(MEASURED), unsaid)).toEqual([
      { path: ['rgb', 'version'], a: '1', b: undefined },
      { path: ['show', 'version'], a: '1', b: undefined },
      { path: ['stats', 'version'], a: '1', b: undefined },
    ])
  })

  it('names the recipe’s inputs and outputs that differ', () => {
    const other = edited(MEASURED, (r) => {
      r.inputs = { raw: { kind: 'image', channels: 3, sample: 'u16' } }
      r.outputs = { image: 'rgb.image' }
    })
    expect(paths(differences(ran(MEASURED), ran(other)))).toEqual([
      'inputs.raw',
      'outputs.image',
      'outputs.table',
    ])
  })

  it('names how they ran: the calibration, the tiles, the backend and Tetera', () => {
    const calibrated = ran(MEASURED, {
      inputs: {
        dataset: 'id-first',
        calibration: { objective: '10x', version: 3 },
        given: { raw: 'frames' },
      },
      tiles: [1024, 512],
      backend: 'cpu',
      tetera: '0.2.0',
    })
    expect(differences(ran(MEASURED), calibrated)).toEqual([
      { path: ['calibration'], a: 'none', b: '10x, 3' },
      { path: ['tiles'], a: 'whole', b: '1024 × 512' },
      { path: ['backend'], a: 'cuda', b: 'cpu' },
      { path: ['tetera'], a: '0.1.0', b: '0.2.0' },
    ])
  })

  it('says ? for a calibration’s part unsaid, and none without inputs', () => {
    const partly = ran(MEASURED, {
      inputs: { dataset: 'x', calibration: { objective: null, version: null }, given: {} },
    } as unknown as Partial<Provenance>)
    expect(differences(ran(MEASURED), partly)).toEqual([
      { path: ['calibration'], a: 'none', b: '?, ?' },
    ])
    const none = ran(MEASURED, { inputs: undefined } as unknown as Partial<Provenance>)
    expect(differences(ran(MEASURED), none)).toEqual([])
  })
})

describe('what has changed since a run', () => {
  it('is nothing for the recipe as it ran, its versions and parameters filled in', () => {
    const saved = edited(MEASURED, (r) => {
      delete r.nodes[0]!.params
      r.nodes[2]!.params = {}
    })
    const filled = ran(MEASURED)
    filled.recipe.nodes[0]!.params = { pattern: 'rggb' }
    filled.recipe.nodes[2]!.params = { at: 1 }
    params(filled.recipe, 1).extra = []
    // Its name begins as one the saved recipe names does.
    params(filled.recipe, 1).level = 3
    expect(changes(filled, saved)).toEqual([])
  })

  it('names a parameter changed since, and one given since', () => {
    const saved = edited(MEASURED, (r) => {
      params(r, 1).levels = [{ black: 0, white: 1023 }]
      r.nodes[0]!.params = { pattern: 'gbrg' }
    })
    expect(changes(ran(MEASURED), saved)).toEqual([
      { path: ['show', 'parameters', 'levels', '0', 'white'], a: '4095', b: '1023' },
      { path: ['rgb', 'parameters', 'pattern'], a: undefined, b: '"gbrg"' },
    ])
  })

  it('names a version saved since, but not one left out', () => {
    const saved = edited(MEASURED, (r) => {
      r.nodes[0]!.version = 2
      delete r.nodes[1]!.version
    })
    expect(changes(ran(MEASURED), saved)).toEqual([{ path: ['rgb', 'version'], a: '1', b: '2' }])
  })

  it('names a step gone with all of it, an input or output, and a feed', () => {
    const saved = edited(MEASURED, (r) => {
      r.nodes.splice(2, 1)
      r.outputs = { image: 'show.image' }
      r.nodes[1]!.inputs = { image: 'raw' }
    })
    expect(paths(changes(ran(MEASURED), saved))).toEqual([
      'show.inputs.image',
      'stats.node',
      'stats.version',
      'stats.parameters',
      'stats.inputs.image',
      'outputs.table',
    ])
  })

  it('names a parameter left empty since that had parts as it ran', () => {
    const saved = edited(MEASURED, (r) => (params(r, 1).levels = []))
    expect(changes(ran(MEASURED), saved)).toEqual([
      { path: ['show', 'parameters', 'levels', '0', 'black'], a: '0', b: undefined },
      { path: ['show', 'parameters', 'levels', '0', 'white'], a: '4095', b: undefined },
    ])
  })
})
