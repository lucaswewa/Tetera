// The log as the Logging tab keeps it (P4.11c): the records in the order of their numbers, each
// once, at most `KEPT`, the oldest let go past it, counted by level as they come and go; the
// filters, as the server's search applies them, and what a search sends for them; and where a
// gap in the tail begins. Pure, so they are tested without a page.
import type { components } from '../../api/schema'

/** A record, numbered in the order the server made them. */
export type Entry = components['schemas']['logs_record_data']

/** What a record says. */
export type LogRecord = Entry['record']

/** How severe a record is. */
export type Level = LogRecord['level']

/** The ring the server keeps the newest records in. */
export type Ring = components['schemas']['logs_ring_value']

/** One of the log's files. */
export type LogFile = components['schemas']['logs_files_value'][number]

/** The levels, the least severe first. */
export const LEVELS = [
  'trace',
  'debug',
  'info',
  'warn',
  'error',
  'critical',
] as const satisfies readonly Level[]

/** The most records the tab keeps: past it, the oldest are let go. */
export const KEPT = 100_000

/** The records a gap's filling asks for at a time. */
export const GAP = 1_000

/** How often the ring and the files are read, ms. */
export const EVERY = 5_000

/** What the tab lists: the records at `level` or above, from `target` or a module inside it,
 * with `text` in the message or a field. Each left empty asks for every record. */
export interface Filters {
  level: Level | undefined
  target: string
  text: string
}

/** The filters that ask for every record. */
export const EVERYTHING: Filters = { level: undefined, target: '', text: '' }

const rank = (level: Level) => LEVELS.indexOf(level)

/** Whether `record` is one `filters` ask for, as the server's search decides it: at the level
 * or above; from the target, or a module inside it; with the text in the message, a field's
 * name or its value, whatever its case. */
export function matches(filters: Filters, record: LogRecord): boolean {
  if (filters.level !== undefined && rank(record.level) < rank(filters.level)) return false
  const target = filters.target.trim()
  if (target !== '' && record.target !== target && !record.target.startsWith(`${target}::`))
    return false
  const text = filters.text.trim().toLowerCase()
  if (text === '') return true
  const has = (said: string) => said.toLowerCase().includes(text)
  return (
    has(record.message) || Object.entries(record.fields ?? {}).some(([k, v]) => has(k) || has(v))
  )
}

/** What a search sends for `filters`: each that asks for something, and `more`. */
export function searchInput(filters: Filters, more: { limit: number; after_seq?: number }) {
  const target = filters.target.trim()
  const text = filters.text.trim()
  return {
    ...(filters.level === undefined ? {} : { level: filters.level }),
    ...(target === '' ? {} : { target }),
    ...(text === '' ? {} : { text }),
    ...more,
  }
}

/** Whether record `seq`, heard in the tail, leaves a gap after `through`, the last accounted
 * for: the records between were missed. */
export const leavesGap = (through: number | undefined, seq: number) =>
  through !== undefined && seq > through + 1

/** A count of each level. */
export type Counts = Record<Level, number>

const none = (): Counts => ({ trace: 0, debug: 0, info: 0, warn: 0, error: 0, critical: 0 })

/** The records kept: in the order of their numbers, each once, at most `most`. */
export class Book {
  readonly #entries: Entry[] = []
  #counts = none()

  constructor(readonly most: number = KEPT) {}

  /** The records, the oldest first. */
  get entries(): readonly Entry[] {
    return this.#entries
  }

  /** How many there are of each level. */
  get counts(): Readonly<Counts> {
    return this.#counts
  }

  /** The newest record's number, if any is kept. */
  get last(): number | undefined {
    return this.#entries.at(-1)?.seq
  }

  /** Adds `more`, each in its place, once; the oldest past `most` let go. How many were new. */
  add(more: Iterable<Entry>): number {
    const entries = this.#entries
    let added = 0
    for (const entry of more) {
      const last = entries.at(-1)
      if (last === undefined || entry.seq > last.seq) entries.push(entry)
      else {
        const at = place(entries, entry.seq)
        if (entries[at]?.seq === entry.seq) continue
        entries.splice(at, 0, entry)
      }
      this.#counts[entry.record.level] += 1
      added += 1
    }
    const over = entries.length - this.most
    if (over > 0) {
      for (const gone of entries.splice(0, over)) this.#counts[gone.record.level] -= 1
    }
    return added
  }

  /** Lets every record go. */
  clear(): void {
    this.#entries.length = 0
    this.#counts = none()
  }
}

/** Where a record numbered `seq` goes in `entries`, by its number: the first not before it. */
function place(entries: readonly Entry[], seq: number): number {
  let [low, high] = [0, entries.length]
  while (low < high) {
    const middle = (low + high) >>> 1
    if (entries[middle]!.seq < seq) low = middle + 1
    else high = middle
  }
  return low
}
