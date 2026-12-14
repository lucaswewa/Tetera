/**
 * A JSON Schema read into the fields a form draws (Q87, P4.07c), for the schemas that schemars and
 * Tetera's Python make; what isn't among them is `json`, edited as text. With it, the value a form
 * starts from, what a value lacks, and which field a server's refusal names. No Vue in it.
 *
 * A value is the JSON it makes, but for what isn't typed yet: a number is `NaN`, a text or a
 * choice empty, and JSON text, or what is left out, `undefined`.
 */

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json }
export type Schema = { readonly [key: string]: unknown }
/** A form's value, or a part of it. */
export type Value =
  null | undefined | boolean | number | string | Value[] | { [key: string]: Value }
export type Values = { [key: string]: Value }

/** One of a few, with what its schema says of it. */
export interface Option {
  readonly value: string
  readonly hint: string | undefined
}

/** A property of an object. */
export interface Named {
  readonly name: string
  readonly required: boolean
  readonly field: Field
}

type Kind =
  | { readonly kind: 'switch' | 'json' }
  /** Text: of several lines, for Markdown (P4.10d‴), or one. */
  | { readonly kind: 'text'; readonly lines: boolean }
  | {
      readonly kind: 'number'
      readonly whole: boolean
      readonly min: number | undefined
      readonly max: number | undefined
    }
  | { readonly kind: 'choice'; readonly options: readonly Option[] }
  | { readonly kind: 'object'; readonly fields: readonly Named[] }
  /** One of a few objects, told apart by the constant that its `tag` is. */
  | {
      readonly kind: 'variants'
      readonly tag: string
      readonly variants: readonly (Option & { readonly fields: readonly Named[] })[]
    }
  | { readonly kind: 'list'; readonly item: Field; readonly least: number }
  /** A fixed number of them. */
  | { readonly kind: 'tuple'; readonly item: Field; readonly count: number }

export type Field = Kind & {
  readonly label: string
  readonly hint: string | undefined
  /** The schema's default, when it has one. */
  readonly start: Json | undefined
  /** What it is when it is unset, `null` or left out; absent, it can't be. */
  readonly unset?: 'null' | 'out'
}

const isSchema = (value: unknown): value is Schema =>
  typeof value === 'object' && value !== null && !Array.isArray(value)
const schemas = (value: unknown): Schema[] => (Array.isArray(value) ? value.filter(isSchema) : [])
const number = (value: unknown) => (typeof value === 'number' ? value : undefined)

/** What a string of Markdown says it is (P4.10d‴): it is typed in lines. */
const MARKDOWN = 'text/markdown'

/** Units as a name ends in them. */
const UNITS: Record<string, string> = { um: 'µm', um2: 'µm²', ms: 'ms', s: 's', px: 'px', deg: '°' }

/** `name` without its unit, and the unit. */
function parts(name: string): [string, string | undefined] {
  const [, plain, unit] = /^(.+)_([a-z]+2?)$/.exec(name) ?? []
  const known = unit === undefined ? undefined : UNITS[unit]
  return known === undefined ? [name, undefined] : [plain!, known]
}

/** A label from a property's name: `settle_ms` is *Settle, ms*; a coordinate stays as it is. */
export function labelOf(name: string): string {
  const [plain, unit] = parts(name)
  const words = plain.replaceAll('_', ' ')
  const said = words.length < 3 ? words : words[0]!.toUpperCase() + words.slice(1)
  return unit === undefined ? said : `${said}, ${unit}`
}

/** A description as a hint: one line, what is in code marks in quotes. */
const hinted = (schema: Schema) =>
  typeof schema.description === 'string'
    ? schema.description.replace(/\s*\n\s*/g, ' ').replace(/`([^`]*)`/g, '‘$1’')
    : undefined

/** The constants that `schema` is one of, each with what is said of it; none if it isn't. */
function constants(schema: Schema): Option[] | undefined {
  if (typeof schema.const === 'string') return [{ value: schema.const, hint: hinted(schema) }]
  if (Array.isArray(schema.enum)) {
    const all = schema.enum.filter((value) => typeof value === 'string')
    return all.length === schema.enum.length
      ? all.map((value) => ({ value, hint: undefined }))
      : undefined
  }
  const of = schemas(schema.oneOf).map(constants)
  return of.length > 0 && of.every((o) => o !== undefined) ? of.flat() : undefined
}

/** The property that tells `all` apart, each having a constant of its own for it. */
function tagOf(all: readonly Schema[]): string | undefined {
  const properties = all.map((one) => (isSchema(one.properties) ? one.properties : {}))
  const tells = (name: string) =>
    properties.every((p) => isSchema(p[name]) && typeof p[name].const === 'string')
  return Object.keys(properties[0] ?? {}).find(tells)
}

/** `root`'s field: the whole form, an object's or one of a few objects', if it can be drawn. */
export function read(root: Schema): Field {
  /** `schema` with what its `$ref` refers to, what stands beside the reference kept. One that
   * refers to what it is in, `within`, has no end: it is JSON. */
  function resolved(schema: Schema, within: readonly string[]): [Schema, readonly string[]] {
    const { $ref: ref, ...beside } = schema
    if (typeof ref !== 'string') return [schema, within]
    const name = ref.startsWith('#/$defs/') ? ref.slice('#/$defs/'.length) : ''
    const target = isSchema(root.$defs) ? root.$defs[name] : undefined
    if (!isSchema(target) || within.includes(name)) return [beside, within]
    return resolved({ ...target, ...beside }, [...within, name])
  }

  function named(schema: Schema, within: readonly string[], but?: string): Named[] {
    const properties = isSchema(schema.properties) ? schema.properties : {}
    const required = Array.isArray(schema.required) ? schema.required : []
    // schemars sorts the properties by name; `required` keeps the order they were declared in.
    const optional = Object.keys(properties).filter((name) => !required.includes(name))
    return [...required, ...optional]
      .filter((name): name is string => name !== but && isSchema(properties[name as string]))
      .map((name) => {
        const needed = required.includes(name)
        const field = fieldOf(properties[name] as Schema, name, within)
        // Not required, with no default: it may be left out.
        const out = !needed && field.start === undefined && field.unset === undefined
        return { name, required: needed, field: out ? { ...field, unset: 'out' } : field }
      })
  }

  function kindOf(schema: Schema, within: readonly string[]): Kind {
    const options = constants(schema)
    if (options !== undefined) return { kind: 'choice', options }
    const of = schemas(schema.oneOf).map((one) => resolved(one, within))
    const tag = tagOf(of.map(([one]) => one))
    if (tag !== undefined) {
      const variants = of.map(([one, inside]) => ({
        value: ((one.properties as Schema)[tag] as Schema).const as string,
        hint: hinted(one),
        fields: named(one, inside, tag),
      }))
      return { kind: 'variants', tag, variants }
    }
    switch (schema.type) {
      case 'boolean':
        return { kind: 'switch' }
      case 'string':
        return { kind: 'text', lines: schema.contentMediaType === MARKDOWN }
      case 'integer':
      case 'number': {
        const [min, max] = [number(schema.minimum), number(schema.maximum)]
        return { kind: 'number', whole: schema.type === 'integer', min, max }
      }
      case 'object':
        return isSchema(schema.properties) || schema.additionalProperties === false
          ? { kind: 'object', fields: named(schema, within) }
          : { kind: 'json' }
      case 'array': {
        if (!isSchema(schema.items)) return { kind: 'json' }
        const item = fieldOf(schema.items, '', within)
        const [least, most] = [number(schema.minItems) ?? 0, number(schema.maxItems)]
        return least === most
          ? { kind: 'tuple', item, count: least }
          : { kind: 'list', item, least }
      }
      default:
        return { kind: 'json' }
    }
  }

  function fieldOf(given: Schema, name: string, within: readonly string[]): Field {
    let [schema, inside] = resolved(given, within)
    let unset: 'null' | undefined
    // Null, or what the other is, as schemars says it, `anyOf`, or a Thing's description, `oneOf`
    // (P4.10d‴): what is said beside the two is said of it.
    const pair = (['anyOf', 'oneOf'] as const).find((key) => {
      const all = schemas(schema[key])
      return all.length === 2 && all.filter((one) => one.type === 'null').length === 1
    })
    if (pair !== undefined) {
      const { [pair]: two, ...beside } = schema
      const some = schemas(two).find((one) => one.type !== 'null')!
      ;[schema, inside] = resolved({ ...some, ...beside }, inside)
      unset = 'null'
    } else if (Array.isArray(schema.type) && schema.type.includes('null')) {
      const types = schema.type.filter((type) => type !== 'null')
      schema = { ...schema, type: types.length === 1 ? types[0] : types }
      unset = 'null'
    }
    return {
      ...kindOf(schema, inside),
      label: typeof schema.title === 'string' && name !== '' ? schema.title : labelOf(name),
      hint: hinted(schema),
      start: schema.default as Json | undefined,
      ...(unset === undefined ? {} : { unset }),
    }
  }

  return fieldOf(root, '', [])
}

const started = (fields: readonly Named[]): Values =>
  Object.fromEntries(fields.map(({ name, field }) => [name, initial(field)]))

/** The variant of `field` that `value` is. */
export function variantOf(field: Field & { kind: 'variants' }, value: Value) {
  const tag = isValues(value) ? value[field.tag] : undefined
  return field.variants.find((variant) => variant.value === tag)
}

export const isValues = (value: Value): value is Values =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** What `field` starts from: its default, with what that leaves to others' defaults; unset, if it
 * may be; or nothing typed. */
export function initial(field: Field): Value {
  // A copy by its JSON: `structuredClone` refuses what a Thing's property gives, which is reactive.
  if (field.start !== undefined)
    return filledIn(field, JSON.parse(JSON.stringify(field.start)) as Json)
  return field.unset === undefined ? blank(field) : field.unset === 'null' ? null : undefined
}

/** `value`, a default of `field`'s, with the fields that it leaves out. */
function filledIn(field: Field, value: Value): Value {
  if (!isValues(value)) return value
  if (field.kind === 'object') return { ...started(field.fields), ...value }
  if (field.kind === 'variants')
    return { ...started(variantOf(field, value)?.fields ?? []), ...value }
  return value
}

/** `field` set, with nothing typed in it. */
export function blank(field: Field): Value {
  switch (field.kind) {
    case 'switch':
      return false
    case 'number':
      return NaN
    case 'text':
    case 'choice':
      return ''
    case 'object':
      return started(field.fields)
    case 'variants':
      return chosen(field, field.variants[0]!.value)
    case 'list':
      return Array.from({ length: field.least }, () => initial(field.item))
    case 'tuple':
      return Array.from({ length: field.count }, () => initial(field.item))
    case 'json':
      return undefined
  }
}

/** `field`'s variant `value`, as it starts. */
export function chosen(field: Field & { kind: 'variants' }, value: string): Values {
  const variant = field.variants.find((one) => one.value === value)
  return { [field.tag]: value, ...started(variant?.fields ?? []) }
}

const at = (path: string, name: string | number) => (path === '' ? `${name}` : `${path}.${name}`)

/** The paths of the fields that `value` lacks, in the form's order: none once it can be sent. */
export function lacks(field: Field, value: Value, path = ''): string[] {
  if (field.unset !== undefined && (value === null || value === undefined)) return []
  const inside = (fields: readonly Named[]) =>
    fields.flatMap(({ name, field: one }) =>
      lacks(one, isValues(value) ? value[name] : undefined, at(path, name)),
    )
  switch (field.kind) {
    case 'switch':
      return []
    case 'number':
      return typeof value === 'number' && !Number.isNaN(value) ? [] : [path]
    case 'text':
      // Nothing may be the text itself, where the schema's default is.
      return value !== '' || field.start === '' ? [] : [path]
    case 'choice':
      return value !== '' ? [] : [path]
    case 'json':
      return value !== undefined ? [] : [path]
    case 'object':
      return inside(field.fields)
    case 'variants':
      return inside(variantOf(field, value)?.fields ?? [])
    case 'list':
    case 'tuple': {
      const items = Array.isArray(value) ? value : []
      if (field.kind === 'list' && items.length < field.least) return [path]
      return items.flatMap((item, i) => lacks(field.item, item, at(path, i)))
    }
  }
}

/** The path of the field a JSON Pointer (RFC 6901) names: its tokens, unescaped, joined by dots;
 * the empty pointer, the whole, is the empty path. */
export const pathOf = (pointer: string) =>
  pointer
    .split('/')
    .slice(1)
    .map((token) => token.replaceAll('~1', '/').replaceAll('~0', '~'))
    .join('.')

/** Whether a field at `path` is shown in `root`'s form, `value` its value: not the whole, nor a
 * variant's field that isn't chosen, nor an item past a list's end. */
export function shows(root: Field, value: Value, path: string): boolean {
  let field = root
  let now: Value | undefined = value
  for (const part of path.split('.')) {
    if (field.kind === 'object' || field.kind === 'variants') {
      const fields =
        field.kind === 'object' ? field.fields : (variantOf(field, now ?? null)?.fields ?? [])
      const found = fields.find(({ name }) => name === part)
      if (found === undefined) return false
      field = found.field
      now = isValues(now ?? null) ? (now as Values)[part] : undefined
    } else if (field.kind === 'list' || field.kind === 'tuple') {
      const items = Array.isArray(now) ? now : []
      if (!/^\d+$/.test(part) || Number(part) >= items.length) return false
      field = field.item
      now = items[Number(part)]
    } else return false
  }
  return true
}

/** `value`, which lacks nothing, as it is sent: what is left out gone. */
export const given = (value: Value): Json => JSON.parse(JSON.stringify(value)) as Json

/** The path of the field that `why`, a server's refusal of `value`, names: in code marks, or in
 * words after *its*, as *its settle is 0 ms or more* names `settle_ms`. None if it names none of
 * those shown, or two with the one name. A list's items aren't looked in, as it doesn't say which. */
export function namedBy(root: Field, value: Value, why: string): string | undefined {
  const told = (name: string) => {
    const words = parts(name)[0].replaceAll('_', ' ')
    return why.includes(`\`${name}\``) || new RegExp(`\\bits ${literal(words)}(?![\\w-])`).test(why)
  }
  function look(field: Field, value: Value, path: string): string[] {
    if (!isValues(value)) return []
    const fields =
      field.kind === 'object'
        ? field.fields
        : field.kind === 'variants'
          ? (variantOf(field, value)?.fields ?? [])
          : []
    return fields.flatMap(({ name, field: one }) => {
      const inside = look(one, value[name], at(path, name))
      return told(name) ? [at(path, name), ...inside] : inside
    })
  }
  const paths = look(root, value, '')
  return paths.length === 1 ? paths[0] : undefined
}

const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
