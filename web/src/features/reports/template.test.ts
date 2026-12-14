// A template's edits (P4.10d‴): a block of each kind added as the server would read it, moved,
// changed and removed; an edit that changes nothing the same template, so not a step to undo; a
// change that says the same, its keys in another order or what is null left out, not a change;
// and a name checked as the server checks it.
import { describe, expect, it } from 'vitest'
import { STOCK_TEMPLATES } from '../../../test/reports'
import {
  BLANK,
  blockOf,
  changedBlock,
  KINDS,
  movedBlock,
  nameFault,
  named,
  same,
  summarised,
  titled,
  withBlock,
  withoutBlock,
  type Template,
} from './template'

const recognition = STOCK_TEMPLATES.find(({ name }) => name === "Recognition's summary")!
const kinds = (template: Template) => template.blocks.map(({ kind }) => kind)

describe('a template’s edits', () => {
  it('adds a block of each kind at the end, holding what the server requires of it', () => {
    let template = BLANK
    for (const kind of KINDS) template = withBlock(template, kind)
    expect(kinds(template)).toEqual(KINDS)
    expect(template.blocks).toEqual([
      { kind: 'heading', text: '', level: 2 },
      { kind: 'text', markdown: '' },
      { kind: 'frame', frame: 0, look: {} },
      { kind: 'image', artifact: '', look: {} },
      { kind: 'annotations', artifact: '', look: {} },
      { kind: 'measurements', frame: 0 },
      { kind: 'chart', artifact: '', column: '', chart: 'histogram' },
      { kind: 'table', artifact: '' },
      { kind: 'report', artifact: '' },
    ])
    for (const kind of KINDS) expect(blockOf(kind)).not.toBe(blockOf(kind))
    expect(BLANK.blocks).toEqual([])
  })

  it('moves a block up and down, and at an end leaves the template as it was', () => {
    const start = recognition
    expect(kinds(start)).toEqual(['text', 'report', 'annotations', 'chart', 'table'])
    const down = movedBlock(start, 0, 1)
    expect(kinds(down)).toEqual(['report', 'text', 'annotations', 'chart', 'table'])
    expect(kinds(movedBlock(down, 1, -1))).toEqual(kinds(start))
    expect(kinds(movedBlock(start, 4, -1))).toEqual([
      'text',
      'report',
      'annotations',
      'table',
      'chart',
    ])
    for (const [at, by] of [
      [0, -1],
      [4, 1],
      [5, -1],
      [-1, 1],
    ] as const)
      expect(movedBlock(start, at, by), `${at} by ${by}`).toBe(start)
    expect(start.blocks[0]!.kind).toBe('text')
  })

  it('removes a block, and one that isn’t there leaves the template as it was', () => {
    expect(kinds(withoutBlock(recognition, 1))).toEqual(['text', 'annotations', 'chart', 'table'])
    expect(kinds(withoutBlock(recognition, 4))).toEqual(['text', 'report', 'annotations', 'chart'])
    for (const at of [-1, 5]) expect(withoutBlock(recognition, at)).toBe(recognition)
  })

  it('changes a block, and a change that says the same is none', () => {
    const changed = changedBlock(recognition, 1, { kind: 'report', artifact: 'notes' })
    expect(changed.blocks[1]).toEqual({ kind: 'report', artifact: 'notes' })
    expect(changed.blocks.filter((_, k) => k !== 1)).toEqual(
      recognition.blocks.filter((_, k) => k !== 1),
    )
    expect(changedBlock(recognition, 5, { kind: 'report', artifact: 'x' })).toBe(recognition)
    // Its keys in another order, and what is null or left out alike: as the server reads it.
    const chart = recognition.blocks[3]!
    if (chart.kind !== 'chart') throw new Error('the fourth block is a chart')
    const reordered = Object.fromEntries(Object.entries(chart).reverse()) as typeof chart
    expect(changedBlock(recognition, 3, reordered)).toBe(recognition)
    expect(changedBlock(recognition, 3, { ...chart, bins: null, caption: undefined })).toBe(
      recognition,
    )
    expect(changedBlock(recognition, 3, { ...chart, bins: 12 }).blocks[3]).toMatchObject({
      bins: 12,
    })
    const frame = { kind: 'frame', frame: 0, look: { white: null } } as const
    expect(same(frame, { kind: 'frame', frame: 0, look: {} })).toBe(true)
    expect(same(frame, { kind: 'frame', frame: 0, look: { white: 4095 } })).toBe(false)
    expect(same({ kind: 'table', artifact: 'a' }, { kind: 'report', artifact: 'a' })).toBe(false)
  })

  it('names, says what it makes and titles it, and the same again is no edit', () => {
    const one = titled(summarised(named(BLANK, 'Mine'), 'Mine, made.'), 'Of {name}')
    expect(one).toEqual({ name: 'Mine', summary: 'Mine, made.', title: 'Of {name}', blocks: [] })
    expect(named(one, 'Mine')).toBe(one)
    expect(summarised(one, 'Mine, made.')).toBe(one)
    expect(titled(one, 'Of {name}')).toBe(one)
    expect(BLANK.title).toBe('{name}')
  })

  it('checks a name as the server does', () => {
    expect(nameFault('')).toBe('unnamed')
    for (const fine of ['Mine', 'a'.repeat(64), 'Ünïcode 名前', 'a b'])
      expect(nameFault(fine), fine).toBeUndefined()
    for (const wrong of [' Mine', 'Mine ', 'a'.repeat(65), 'a\tb', 'a\nb'])
      expect(nameFault(wrong), JSON.stringify(wrong)).toBe('malformed')
    // Characters, not UTF-16's units, are counted.
    expect(nameFault('😀'.repeat(64))).toBeUndefined()
  })
})
