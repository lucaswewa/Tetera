// A block's form, read from the `reports` Thing's recorded description (P4.10d‴): a kind for each
// block, the kind not among its fields; a heading's level and a chart's bins, their limits said in
// their hints, which the server checks as a template is saved; text of several lines for Markdown;
// what may be left out, so. And none without the schema.
import { describe, expect, it } from 'vitest'
import things from '../../../test/things.json'
import type { ThingDescription } from '../../api/things'
import { blockField } from './library'
import { KINDS } from './template'

const reports = (things.descriptions as Record<string, ThingDescription>).reports!

describe('a block’s form', () => {
  it('is one of a kind for each block, as the server describes them', () => {
    const field = blockField(reports)!
    expect(field.tag).toBe('kind')
    expect(field.variants.map(({ value }) => value).sort()).toEqual([...KINDS].sort())
    const fields = (kind: string) =>
      Object.fromEntries(
        field.variants.find(({ value }) => value === kind)!.fields.map((one) => [one.name, one]),
      )
    expect(Object.keys(fields('heading'))).toEqual(['text', 'level'])
    expect(fields('heading').level!.field).toMatchObject({
      kind: 'number',
      hint: 'Its level, from 2 to 6.',
    })
    expect(fields('text').markdown!.field).toMatchObject({ kind: 'text', lines: true })
    expect(fields('heading').text!.field).toMatchObject({ kind: 'text', lines: false })
    expect(fields('chart').bins!.field).toMatchObject({ kind: 'number', min: 0 })
    expect(fields('chart').bins!.field.hint).toMatch(/^A histogram's bins, 1 to 100/)
    expect(fields('chart').bins!.field.unset).toBe('null')
    expect(fields('chart').chart!.field).toMatchObject({ kind: 'choice' })
    expect(fields('frame').region!.field).toMatchObject({ kind: 'object', unset: 'null' })
    expect(fields('table').artifact!.field.hint).toContain('its name in a template')
  })

  it('is none without the schema', () => {
    expect(blockField(undefined)).toBeUndefined()
    expect(blockField({ ...reports, actions: {} })).toBeUndefined()
    const flat = { save_template: { forms: [], input: { type: 'object' } } }
    expect(blockField({ ...reports, actions: flat })).toBeUndefined()
    const items = { type: 'string' }
    const text = {
      save_template: {
        forms: [],
        input: { properties: { template: { properties: { blocks: { items } } } } },
      },
    }
    expect(blockField({ ...reports, actions: text })).toBeUndefined()
  })
})
