// A run's table (P4.10b′): its file read as the store writes it (`kinds::csv`, RFC 4180), each
// cell by its column's type; its columns and their units from its artifact's `about`; sorted by
// any column; a hundred rows a page. A row is its outline's by the outline's label and the row's
// first cell, as `nuclei.find` makes them. No Vue in it.

/** What a column's cells hold (`kinds::CellType`). */
export type CellType = 'number' | 'integer' | 'text' | 'boolean'

/** A column: its name, its cells' type, and its unit if it has one. */
export interface Column {
  readonly name: string
  readonly type: CellType
  readonly unit?: string
}

/** A cell: a number, text, true or false, or nothing. */
export type Cell = number | string | boolean | null

/** A table: its columns, and its rows, a cell for each column. */
export interface Table {
  readonly columns: readonly Column[]
  readonly rows: readonly (readonly Cell[])[]
}

/** The rows of a page. */
export const PAGE = 100

const TYPES: readonly string[] = ['number', 'integer', 'text', 'boolean']

/** The columns a table's artifact says it has, in its `about`. Refused, as an `Error`, for what
 * isn't a list of them. */
export function columnsOf(about: unknown): Column[] {
  const { columns } = (about ?? {}) as { columns?: unknown }
  const valid = (one: unknown): one is Column => {
    const { name, type, unit } = (one ?? {}) as Record<string, unknown>
    return (
      typeof name === 'string' &&
      typeof type === 'string' &&
      TYPES.includes(type) &&
      (unit === undefined || unit === null || typeof unit === 'string')
    )
  }
  if (!Array.isArray(columns) || !columns.every(valid)) {
    throw new Error('the table’s artifact doesn’t say what its columns are')
  }
  return columns.map(({ name, type, unit }) => (unit ? { name, type, unit } : { name, type }))
}

/** `text`'s lines, each its cells: a cell in quotes may hold commas, lines' ends and quotes,
 * doubled. An empty cell is `null`; one of empty text, in quotes, is `''`. */
export function parseCsv(text: string): (string | null)[][] {
  const lines: (string | null)[][] = []
  let line: (string | null)[] = []
  let cell = ''
  let quoted = false
  const end = () => {
    line.push(quoted || cell !== '' ? cell : null)
    cell = ''
    quoted = false
  }
  for (let k = 0; k < text.length; k++) {
    const c = text[k]!
    if (c === '"' && cell === '' && !quoted) {
      // In quotes to the next one alone: two together are one in the text.
      quoted = true
      for (k++; k < text.length; k++) {
        if (text[k] !== '"') cell += text[k]
        else if (text[k + 1] === '"') cell += text[++k]
        else break
      }
    } else if (c === ',') {
      end()
    } else if (c === '\r' || c === '\n') {
      if (c === '\r' && text[k + 1] === '\n') k++
      end()
      lines.push(line)
      line = []
    } else {
      cell += c
    }
  }
  if (cell !== '' || quoted || line.length > 0) {
    end()
    lines.push(line)
  }
  return lines
}

/** `text` as a cell of `type`: a number that isn't one is none. */
function typed(text: string | null, type: CellType): Cell {
  if (text === null) return null
  switch (type) {
    case 'number':
    case 'integer': {
      const number = Number(text)
      return text.trim() === '' || Number.isNaN(number) ? null : number
    }
    case 'boolean':
      return text === 'true' ? true : text === 'false' ? false : null
    default:
      return text
  }
}

/** The table in `text`, a table's file, of `columns`. Refused, as an `Error`, if its first line
 * doesn't name them. */
export function readTable(text: string, columns: readonly Column[]): Table {
  const [names = [], ...lines] = parseCsv(text)
  if (names.length !== columns.length || names.some((name, k) => name !== columns[k]!.name)) {
    throw new Error(`the table’s columns are ${names.join(', ')}, not those its artifact says`)
  }
  const rows = lines.map((line) => columns.map(({ type }, k) => typed(line[k] ?? null, type)))
  return { columns, rows }
}

export type Direction = 'ascending' | 'descending'

/** How `a` and `b` are ordered: numbers by size, text by the language, false before true. */
function compare(a: Exclude<Cell, null>, b: Exclude<Cell, null>): number {
  if (typeof a === 'number' && typeof b === 'number') return a - b
  // Text, and false before true, as their words are.
  return String(a).localeCompare(String(b))
}

/** The order of `rows`, their indices, sorted by column `by`, or as read when none; a row with no
 * value there last either way, and rows of one value as they were read. */
export function order(
  rows: readonly (readonly Cell[])[],
  by: number | undefined,
  direction: Direction,
): number[] {
  const all = rows.map((_, k) => k)
  if (by === undefined) return direction === 'ascending' ? all : all.reverse()
  const sign = direction === 'ascending' ? 1 : -1
  return all.sort((a, b) => {
    const [x, y] = [rows[a]![by] ?? null, rows[b]![by] ?? null]
    if (x === null || y === null) return x === y ? 0 : x === null ? 1 : -1
    return sign * compare(x, y)
  })
}

/** A row's key, its first cell as text, which its outline's label is; none for a row without. */
export const keyOf = (row: readonly Cell[]): string | undefined =>
  row[0] === null || row[0] === undefined ? undefined : String(row[0])

/** A cell as shown: a number to four figures, a whole number whole, true or false as `yes` and
 * `no` say. */
export function shownAs(cell: Cell, type: CellType, yes: string, no: string): string {
  if (cell === null) return ''
  if (typeof cell === 'boolean') return cell ? yes : no
  if (typeof cell === 'number' && type === 'number') return String(Number(cell.toPrecision(4)))
  return String(cell)
}
