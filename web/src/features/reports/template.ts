// A report's template as the page edits it (P4.10d‴): its name, what it makes, its title, and its
// blocks, each of a kind, as the server keeps them (P4.10d″); and the edits made to it. An edit
// that changes nothing gives back the template it was given, so that it isn't a step to undo. No
// Vue in it.
import type { Output } from '../../api/actions'

export type Template = Output<'/reports/get_template'>
export type Block = Template['blocks'][number]
export type Kind = Block['kind']

/** The kinds of block, in the order they are offered. */
export const KINDS: readonly Kind[] = [
  'heading',
  'text',
  'frame',
  'image',
  'annotations',
  'measurements',
  'chart',
  'table',
  'report',
]

/** What a template's text is filled with, from the dataset it is made of (P4.10d″). */
export const PLACEHOLDERS = ['{name}', '{project}', '{frames}', '{date}'] as const

/** A template begun from nothing: titled by its dataset's name. */
export const BLANK: Template = { name: '', summary: '', title: '{name}', blocks: [] }

/** A block of `kind` as it is added: what it must have, empty, and the rest as the server has it
 * when it is left out. */
export function blockOf(kind: Kind): Block {
  switch (kind) {
    case 'heading':
      return { kind, text: '', level: 2 }
    case 'text':
      return { kind, markdown: '' }
    case 'frame':
      return { kind, frame: 0, look: {} }
    case 'measurements':
      return { kind, frame: 0 }
    case 'image':
    case 'annotations':
      return { kind, artifact: '', look: {} }
    case 'chart':
      return { kind, artifact: '', column: '', chart: 'histogram' }
    case 'table':
      return { kind, artifact: '' }
    case 'report':
      return { kind, artifact: '' }
  }
}

/** What is wrong with `name` as a template's, as the server checks it (P4.10d″), if anything is. */
export function nameFault(name: string): 'unnamed' | 'malformed' | undefined {
  if (name === '') return 'unnamed'
  const fine =
    [...name].length <= 64 && !name.startsWith(' ') && !name.endsWith(' ') && !/\p{Cc}/u.test(name)
  return fine ? undefined : 'malformed'
}

export const named = (template: Template, name: string): Template =>
  name === template.name ? template : { ...template, name }

export const summarised = (template: Template, summary: string): Template =>
  summary === template.summary ? template : { ...template, summary }

export const titled = (template: Template, title: string): Template =>
  title === template.title ? template : { ...template, title }

/** `template` with a block of `kind` added at its end. */
export const withBlock = (template: Template, kind: Kind): Template => ({
  ...template,
  blocks: [...template.blocks, blockOf(kind)],
})

/** `template` without its block at `at`. */
export function withoutBlock(template: Template, at: number): Template {
  if (!(at >= 0 && at < template.blocks.length)) return template
  return { ...template, blocks: template.blocks.filter((_, k) => k !== at) }
}

/** `template` with its block at `at` moved `by` one up or down: the same template at an end. */
export function movedBlock(template: Template, at: number, by: -1 | 1): Template {
  const to = at + by
  const { blocks } = template
  if (!(at >= 0 && at < blocks.length && to >= 0 && to < blocks.length)) return template
  const moved = [...blocks]
  ;[moved[at], moved[to]] = [blocks[to]!, blocks[at]!]
  return { ...template, blocks: moved }
}

/** `template` with its block at `at` now `block`: the same template if it says the same. */
export function changedBlock(template: Template, at: number, block: Block): Template {
  const was = template.blocks[at]
  if (was === undefined || same(was, block)) return template
  return { ...template, blocks: template.blocks.map((one, k) => (k === at ? block : one)) }
}

/** `value` as it says what it says: its keys in order, and what is null or left out alike, as the
 * server reads them. */
function plain(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(plain)
  if (typeof value !== 'object' || value === null) return value
  return Object.fromEntries(
    Object.entries(value)
      .filter(([, one]) => one !== null && one !== undefined)
      .sort(([a], [b]) => (a < b ? -1 : 1))
      .map(([key, one]) => [key, plain(one)]),
  )
}

/** Whether two blocks say the same. */
export const same = (a: Block, b: Block) => JSON.stringify(plain(a)) === JSON.stringify(plain(b))
