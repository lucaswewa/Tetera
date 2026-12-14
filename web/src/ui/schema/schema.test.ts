import { describe, expect, it } from 'vitest'
import {
  blank,
  chosen,
  given,
  initial,
  labelOf,
  lacks,
  namedBy,
  pathOf,
  read,
  shows,
  type Schema,
} from './schema'

/** The one property `p` of an object, read: required, unless said otherwise. */
function one(schema: Schema, more: Schema = {}) {
  const root = read({ type: 'object', properties: { p: schema }, required: ['p'], ...more })
  return root.kind === 'object' ? root.fields[0]!.field : root
}
const object = (properties: Schema, required: string[] = []) =>
  read({ type: 'object', properties, required })
const names = (field: ReturnType<typeof read>) =>
  field.kind === 'object' ? field.fields.map((f) => f.name) : []

const AT: Schema = {
  oneOf: [
    { type: 'object', description: 'Never.', properties: { at: { const: 'never' } } },
    {
      type: 'object',
      properties: { at: { const: 'every' }, tiles: { type: 'integer', default: 3 } },
      required: ['at', 'tiles'],
    },
  ],
}

describe('a schema read', () => {
  it('gives each type its kind', () => {
    expect(one({ type: 'boolean' }).kind).toBe('switch')
    expect(one({ type: 'string' })).toMatchObject({ kind: 'text', lines: false })
    const markdown = { type: 'string', contentMediaType: 'text/markdown' }
    expect(one(markdown)).toMatchObject({ kind: 'text', lines: true })
    expect(one({ ...markdown, contentMediaType: 'text/plain' })).toHaveProperty('lines', false)
    expect(one({ type: 'number' })).toMatchObject({ kind: 'number', whole: false })
    expect(one({ type: 'integer', minimum: 1, maximum: 9 })).toMatchObject({
      kind: 'number',
      whole: true,
      min: 1,
      max: 9,
    })
    expect(one({ type: 'array', items: { type: 'string' }, minItems: 1 })).toMatchObject({
      kind: 'list',
      least: 1,
      item: { kind: 'text' },
    })
    expect(
      one({ type: 'array', items: { type: 'number' }, minItems: 3, maxItems: 3 }),
    ).toMatchObject({ kind: 'tuple', count: 3, item: { kind: 'number' } })
  })

  it('reads an enum, a constant and a oneOf of them as a choice, each with what is said of it', () => {
    const options = (schema: Schema) => {
      const field = one(schema)
      return field.kind === 'choice' && field.options.map((o) => [o.value, o.hint])
    }
    expect(options({ enum: ['fast', 'slow'] })).toEqual([
      ['fast', undefined],
      ['slow', undefined],
    ])
    expect(options({ const: 'only' })).toEqual([['only', undefined]])
    expect(
      options({ oneOf: [{ const: 'cpu', description: 'The `CPU`.' }, { enum: ['gpu'] }] }),
    ).toEqual([
      ['cpu', 'The ‘CPU’.'],
      ['gpu', undefined],
    ])
  })

  it('reads a oneOf of tagged objects as variants, the tag not among their fields', () => {
    expect(one(AT)).toMatchObject({
      kind: 'variants',
      tag: 'at',
      variants: [
        { value: 'never', hint: 'Never.', fields: [] },
        { value: 'every', fields: [{ name: 'tiles', required: true }] },
      ],
    })
  })

  it('is JSON for what it has no control for', () => {
    const mixed = { oneOf: [{ const: 'frame' }, { type: 'object', properties: { make: {} } }] }
    const untold = { oneOf: [{ properties: { at: { const: 'x' } } }, { type: 'object' }] }
    const bare = [{}, { type: 'object' }, { type: 'array' }, { type: ['string', 'number'] }]
    for (const schema of [mixed, untold, { enum: [1, 'a'] }, ...bare]) {
      expect(one(schema).kind, JSON.stringify(schema)).toBe('json')
    }
  })

  it('follows a reference, with what stands beside it said over what is there', () => {
    const $defs = {
      Light: { enum: ['lamp', 'none'], description: 'A light.', default: 'none' },
      Alias: { $ref: '#/$defs/Light' },
    }
    const beside = { $ref: '#/$defs/Alias', description: 'Which light.' }
    expect(one(beside, { $defs })).toMatchObject({
      kind: 'choice',
      hint: 'Which light.',
      start: 'none',
    })
    expect(one({ $ref: '#/$defs/Missing' }, { $defs }).kind).toBe('json')
    expect(one({ $ref: 'other.json#/Light' }, { $defs }).kind).toBe('json')
  })

  it('ends at one that holds itself, which is JSON there; used twice, it is read twice', () => {
    const $defs = {
      Tree: {
        type: 'object',
        properties: { left: { $ref: '#/$defs/Tree' }, n: { type: 'number' } },
      },
      N: { type: 'number' },
    }
    const tree = one({ $ref: '#/$defs/Tree' }, { $defs })
    expect(tree.kind === 'object' && tree.fields.map((f) => f.field.kind)).toEqual([
      'json',
      'number',
    ])
    const twice = read({
      type: 'object',
      properties: { a: { $ref: '#/$defs/N' }, b: { $ref: '#/$defs/N' } },
      $defs,
    })
    expect(twice.kind === 'object' && twice.fields.map((f) => f.field.kind)).toEqual([
      'number',
      'number',
    ])
  })

  it('follows one to a variant, which may hold itself too', () => {
    const $defs = {
      Node: {
        type: 'object',
        properties: { is: { const: 'node' }, next: { $ref: '#/$defs/Node' } },
      },
      End: { properties: { is: { const: 'end' } }, description: 'The end.' },
    }
    const chain = one({ oneOf: [{ $ref: '#/$defs/Node' }, { $ref: '#/$defs/End' }] }, { $defs })
    expect(chain).toMatchObject({
      kind: 'variants',
      tag: 'is',
      variants: [
        { value: 'node', fields: [{ name: 'next', field: { kind: 'json' } }] },
        { value: 'end', hint: 'The end.' },
      ],
    })
  })

  it('may be unset: null by its type or beside it, or left out with no default', () => {
    const both = { anyOf: [{ type: 'string', description: 'In it.' }, { type: 'null' }] }
    expect(one({ type: ['number', 'null'] })).toMatchObject({ kind: 'number', unset: 'null' })
    expect(one(both)).toMatchObject({ kind: 'text', unset: 'null', hint: 'In it.' })
    expect(one({ ...both, description: 'Beside it.' }).hint).toBe('Beside it.')
    expect(one({ type: 'string' })).not.toHaveProperty('unset')
    expect(one({ type: 'string' }, { required: [] })).toHaveProperty('unset', 'out')
    expect(one({ type: 'string', default: '' }, { required: [] })).not.toHaveProperty('unset')
    expect(one({ type: ['string', 'null'] }, { required: [] })).toHaveProperty('unset', 'null')
    const three = { anyOf: [{ type: 'string' }, { type: 'number' }, { type: 'null' }] }
    expect(one(three).kind).toBe('json')
  })

  it('may be unset by a oneOf of it and null, as a Thing’s description says it', () => {
    const bins = { type: 'integer', minimum: 1, maximum: 100 }
    const said = { description: 'Its bins.', oneOf: [bins, { type: 'null' }] }
    expect(one(said)).toMatchObject({ kind: 'number', whole: true, min: 1, max: 100 })
    expect(one(said)).toMatchObject({ unset: 'null', hint: 'Its bins.' })
    const either = { oneOf: [{ const: 'a' }, { oneOf: [{ const: 'b' }, { const: 'c' }] }] }
    expect(one({ oneOf: [either, { type: 'null' }] })).toMatchObject({ kind: 'choice' })
    expect(one({ oneOf: [{ type: 'null' }, { type: 'null' }] }).kind).toBe('json')
    expect(one({ oneOf: [{ type: 'string' }, { type: 'number' }] })).not.toHaveProperty('unset')
  })

  it('has those required first, in the order they were declared, then the rest', () => {
    const any = { type: 'number' }
    expect(names(object({ a: any, b: any, c: any, d: any }, ['d', 'b']))).toEqual([
      'd',
      'b',
      'a',
      'c',
    ])
    expect(names(object({ a: any }, ['a', 'gone']))).toEqual(['a'])
  })

  it('labels a field by its title, or its name with its unit said as one', () => {
    const labels: [string, string][] = [
      ['settle_ms', 'Settle, ms'],
      ['smallest_um2', 'Smallest, µm²'],
      ['window_radius', 'Window radius'],
      ['x0', 'x0'],
      ['z', 'z'],
      ['ms', 'ms'],
    ]
    for (const [name, label] of labels) expect(labelOf(name)).toBe(label)
    expect(one({ type: 'number', title: 'Level' }).label).toBe('Level')
  })

  it('has its description as its hint, on one line', () => {
    expect(one({ type: 'number', description: 'Every `n`th,\nor `a`.' }).hint).toBe(
      'Every ‘n’th, or ‘a’.',
    )
  })
})

describe("a form's value", () => {
  it('starts at its defaults, unset, or with nothing typed', () => {
    const start = initial(
      object(
        {
          n: { type: 'number' },
          name: { type: 'string' },
          on: { type: 'boolean' },
          raw: {},
          at: { ...AT, default: { at: 'every' } },
          other: AT,
          size: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 },
          list: { type: 'array', items: { type: 'number', default: 7 }, minItems: 1 },
          z: { type: ['number', 'null'] },
          note: { type: 'string' },
          count: { type: 'integer', default: 4 },
        },
        ['n', 'name', 'on', 'raw', 'at', 'other', 'size', 'list'],
      ),
    )
    expect(start).toEqual({
      n: NaN,
      name: '',
      on: false,
      raw: undefined,
      at: { at: 'every', tiles: 3 },
      other: { at: 'never' },
      size: [NaN, NaN],
      list: [7],
      z: null,
      note: undefined,
      count: 4,
    })
  })

  it("doesn't give two forms the one default", () => {
    const field = one({ type: 'array', items: { type: 'number' }, default: [1] })
    expect(initial(field)).not.toBe(initial(field))
    expect(field.start).not.toBe(initial(field))
  })

  it('set, has nothing typed; a variant chosen has its own fields', () => {
    const at = one(AT)
    expect(blank(one({ anyOf: [{ type: 'object', properties: {} }, { type: 'null' }] }))).toEqual(
      {},
    )
    expect(at.kind === 'variants' && chosen(at, 'every')).toEqual({ at: 'every', tiles: 3 })
  })

  it('lacks what was not typed, by path, in its order, and nothing that may be unset', () => {
    const field = object(
      {
        name: { type: 'string' },
        mode: { enum: ['a', 'b'] },
        raw: {},
        at: AT,
        list: {
          type: 'array',
          minItems: 1,
          items: { type: 'object', properties: { x: { type: 'number' } }, required: ['x'] },
        },
        size: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 },
        z: { type: ['number', 'null'] },
        empty: { type: 'string', default: '' },
      },
      ['name', 'mode', 'raw', 'at', 'list', 'size'],
    )
    const value = {
      ...(initial(field) as object),
      at: { at: 'every', tiles: NaN },
      list: [{ x: 1 }, { x: NaN }],
      size: [NaN, 2],
    }
    expect(lacks(field, value)).toEqual(['name', 'mode', 'raw', 'at.tiles', 'list.1.x', 'size.0'])
    expect(lacks(field, { ...value, list: [] })).toContain('list')
    const whole = { name: 'n', mode: 'a', raw: null, at: { at: 'never' }, list: [{ x: 0 }] }
    expect(lacks(field, { ...value, ...whole, size: [0, 0] })).toEqual([])
  })

  it('is sent as JSON, what is left out gone and what is null kept', () => {
    expect(given({ a: undefined, b: null, c: [1, 'x'] })).toEqual({ b: null, c: [1, 'x'] })
  })
})

describe("a server's refusal", () => {
  const field = object({
    settle_ms: { type: 'number' },
    overlap: { type: 'number' },
    over: { type: 'number' },
    frames: { type: 'number' },
    'a.b': { type: 'number' },
    crop: {
      anyOf: [{ type: 'object', properties: { at_um: { type: 'number' } } }, { type: 'null' }],
    },
    at: AT,
    box: { type: 'object', properties: { frames: { type: 'number' } } },
  })
  const value = { at: { at: 'every', tiles: 0 }, crop: { at_um: 1 }, box: {} }
  const at = (why: string, now: object = value) => namedBy(field, { ...value, ...now }, why)

  it('names its field in code marks, or in words', () => {
    expect(
      at("`scans.raster`: its parameters don't parse: missing field `overlap` at line 1"),
    ).toBe('overlap')
    expect(at('`scans.raster`: its settle is 0 ms or more, not -1')).toBe('settle_ms')
    expect(at('its overlap is 0 to 0.5, not 0.9')).toBe('overlap')
    expect(at('missing field `tiles` at line 1 column 107')).toBe('at.tiles')
    expect(at('`at_um` is three numbers')).toBe('crop.at_um')
  })

  it("names none when it doesn't say, says one of two, or one that isn't shown", () => {
    expect(at('the stage is busy')).toBeUndefined()
    expect(at('its overlapping tiles')).toBeUndefined()
    expect(at('a settle is 0 ms or more')).toBeUndefined()
    expect(at('its a-b is wrong')).toBeUndefined()
    expect(at('`frames` is between 1 and 10')).toBeUndefined()
    expect(at('`tiles` is 1 or more', { at: { at: 'never' } })).toBeUndefined()
    expect(at('`at_um` is three numbers', { crop: null })).toBeUndefined()
  })
})

describe("a check's pointer", () => {
  it('names a path, its tokens unescaped', () => {
    expect(pathOf('')).toBe('')
    expect(pathOf('/width')).toBe('width')
    expect(pathOf('/levels/0/black')).toBe('levels.0.black')
    expect(pathOf('/a~1b/~0c')).toBe('a/b.~c')
    expect(pathOf('/~01')).toBe('~1')
  })

  it('names a field shown, or none: the whole, a field not there, an item past the end', () => {
    const field = read({
      type: 'object',
      properties: {
        n: { type: 'number' },
        pair: { type: 'array', items: { type: 'number' }, minItems: 2, maxItems: 2 },
        list: { type: 'array', items: { type: 'object', properties: { x: { type: 'number' } } } },
      },
      required: ['n', 'pair', 'list'],
    })
    const value = { n: 1, pair: [1, 2], list: [{ x: 1 }] }
    expect(shows(field, value, '')).toBe(false)
    expect(shows(field, value, 'n')).toBe(true)
    expect(shows(field, value, 'm')).toBe(false)
    expect(shows(field, value, 'n.x')).toBe(false)
    expect(shows(field, value, 'pair.1')).toBe(true)
    expect(shows(field, value, 'pair.2')).toBe(false)
    expect(shows(field, value, 'pair.one')).toBe(false)
    expect(shows(field, value, 'list.0.x')).toBe(true)
    expect(shows(field, value, 'list.0.y')).toBe(false)
    expect(shows(field, { n: 1 }, 'list.0')).toBe(false)
  })
})
