import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import {
  blank,
  given,
  initial,
  lacks,
  read,
  type Field,
  type Schema,
  type Value,
} from '../../ui/schema/schema'
import SchemasPage from './SchemasPage.vue'
import recorded from './schemas.json'

const schemas: Record<string, Schema> = recorded
/** Those of the repository's extensions: not the one made to have every kind, nor a fixture's. */
const extensions = Object.keys(schemas).filter((name) => !/^(every|fixture)/.test(name))

/** Every field in `field`, itself among them, by its path. */
function all(field: Field, path = ''): [string, Field][] {
  const fields =
    field.kind === 'object'
      ? field.fields
      : field.kind === 'variants'
        ? field.variants.flatMap((v) =>
            v.fields.map((f) => ({ ...f, name: `${v.value}/${f.name}` })),
          )
        : field.kind === 'list' || field.kind === 'tuple'
          ? [{ name: '*', field: field.item }]
          : []
  return [[path, field], ...fields.flatMap((f) => all(f.field, `${path}.${f.name}`))]
}

/** `value` with what `field` lacks typed. */
function typed(field: Field, value: Value): Value {
  if (field.unset !== undefined && (value === null || value === undefined)) return value
  switch (field.kind) {
    case 'number':
      return Number.isNaN(value) ? (field.min ?? 1) : value
    case 'text':
      return value === '' ? 'a' : value
    case 'choice':
      return value === '' ? field.options[0]!.value : value
    case 'object':
      return Object.fromEntries(
        field.fields.map((f) => [f.name, typed(f.field, (value as Record<string, Value>)[f.name])]),
      )
    case 'list':
      return [typed(field.item, blank(field.item))]
    case 'tuple':
      return (value as Value[]).map((item) => typed(field.item, item))
    default:
      return value
  }
}

describe("the repository's extensions' schemas", () => {
  it('are all here: eleven workflows and two panels', () => {
    expect(extensions).toHaveLength(13)
  })

  it.each(extensions)('%s is drawn whole, nothing in it as JSON, each field labelled', (name) => {
    const fields = all(read(schemas[name]!)).slice(1)
    expect(fields.length).toBeGreaterThan(1)
    for (const [path, field] of fields) {
      expect(field.kind, path).not.toBe('json')
      if (!path.endsWith('*')) expect(field.label, path).not.toBe('')
    }
  })

  it.each(extensions)('%s has all it needs once what it lacks is typed', (name) => {
    const field = read(schemas[name]!)
    const { required = [], properties } = schemas[name]! as {
      required?: string[]
      properties: object
    }
    const value = typed(field, initial(field))
    expect(lacks(field, value)).toEqual([])
    const sent = given(value) as object
    for (const one of required) expect(sent).toHaveProperty([one])
    expect(Object.keys(properties)).toEqual(expect.arrayContaining(Object.keys(sent)))
  })

  it('have, in scans.raster, its autofocus as one of three, at the first tile', () => {
    const field = read(schemas['scans.raster']!)
    const autofocus = field.kind === 'object' && field.fields.find((f) => f.name === 'autofocus')
    expect(autofocus).toMatchObject({
      field: {
        kind: 'variants',
        tag: 'at',
        variants: [{ value: 'never' }, { value: 'first' }, { value: 'every' }],
      },
    })
    expect(initial(field)).toMatchObject({ autofocus: { at: 'first' } })
  })
})

describe('the schemas page', () => {
  const keys = () =>
    createI18n({
      legacy: false,
      locale: 'en',
      messages: {},
      missingWarn: false,
      fallbackWarn: false,
    })
  const show = () => mount(SchemasPage, { global: { plugins: [keys()] }, attachTo: document.body })

  it('draws a form of every kind, and the value it makes', async () => {
    const page = show()
    const kinds = new Set(all(read(schemas['every kind']!)).map(([, field]) => field.kind))
    expect([...kinds].sort()).toEqual([
      'choice',
      'json',
      'list',
      'number',
      'object',
      'switch',
      'text',
      'tuple',
      'variants',
    ])
    expect(JSON.parse(page.get('pre').text())).toMatchObject({ count: 4, light: 'lamp' })
    await page.get('[data-field="name"] input').setValue('n')
    expect(JSON.parse(page.get('pre').text())).toMatchObject({ name: 'n' })
    page.unmount()
  })

  it('draws another as it is chosen, checks it, and shows a refusal where it goes', async () => {
    const page = show()
    page
      .get('[data-field="schema"]')
      .getComponent({ name: 'Select' })
      .vm.$emit('update:modelValue', 'samples.regions_panel')
    await flushPromises()
    expect(JSON.parse(page.get('pre').text())).toEqual({ level: 128, smallest: 4 })
    await page.get('button.check').trigger('click')
    expect(page.get('[role="status"]').text()).toBe('schemasPage.ready')
    await page.get('[data-field="level"] input').setValue('7')
    await page.get('[data-field="level"] input').trigger('blur')
    expect(page.get('[role="status"]').text(), 'of what it was').toBe('')
    await page.get('section input').setValue('`smallest` is 0, below 1')
    await flushPromises()
    expect(page.get('[data-field="smallest"] .error').text()).toBe('`smallest` is 0, below 1')
    page.unmount()
  })
})
