// A run's values as a table (P4.09b′): a row a frame, a column each scalar the recipe gave, and
// each name of each table it gave, as a batch keeps them, each frame's `values` by the recipe's
// output; sorted by any column. Read from the server 1,000 frames at a time. No Vue in it.
import { act, type Output } from '../../api/actions'
import type { Api } from '../../api/client'

export type Frame = Output<'/datasets/frames'>[number]

/** A number to seven figures, as the Gallery shows a frame's values. */
export const figures = (value: number) => String(Number(value.toPrecision(7)))

/** The most frames the server gives at a time. */
export const PAGE = 1_000

/** The rows of a table shown at a time. */
export const SHOWN = 100

/** A column: a scalar output's, or one name of a table output's. Its key is `output` for a
 * scalar, and `output.name` for a table's name: an output's name holds no dot. */
export interface Column {
  key: string
  output: string
  name?: string
}

/** A row: a frame's place, its name if it has one, and its values by column key. */
export interface Row {
  index: number
  name: string | null
  cells: ReadonlyMap<string, number>
}

const isNumber = (value: unknown): value is number => typeof value === 'number'
const isTable = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** Each of a frame's values, by its column. */
function cellsOf(values: unknown): [Column, number][] {
  if (!isTable(values)) return []
  return Object.entries(values).flatMap(([output, value]): [Column, number][] => {
    if (isNumber(value)) return [[{ key: output, output }, value]]
    if (!isTable(value)) return []
    return Object.entries(value)
      .filter((one): one is [string, number] => isNumber(one[1]))
      .map(([name, number]) => [{ key: `${output}.${name}`, output, name }, number])
  })
}

/** `frames`' columns, in the order first seen, and their rows. */
export function tableOf(frames: readonly Frame[]): { columns: Column[]; rows: Row[] } {
  const columns = new Map<string, Column>()
  const rows = frames.map(({ index, name, values }) => {
    const cells = new Map<string, number>()
    for (const [column, number] of cellsOf(values)) {
      // A map keeps a key where it was first set.
      columns.set(column.key, column)
      cells.set(column.key, number)
    }
    return { index, name: name ?? null, cells }
  })
  return { columns: [...columns.values()], rows }
}

export type Direction = 'ascending' | 'descending'

/** `rows` sorted by column `key`, or by their place when none; a row without a value in it last
 * either way, and rows of one value as they were, by their place. */
export function sorted(rows: readonly Row[], key: string | undefined, direction: Direction): Row[] {
  const sign = direction === 'ascending' ? 1 : -1
  // Last, either way; two without a value are ∞ - ∞, NaN, which a sort takes as alike.
  const missing = sign * Infinity
  const of = (row: Row) => (key === undefined ? row.index : (row.cells.get(key) ?? missing))
  return [...rows].sort((a, b) => (of(a) - of(b)) * sign)
}

/** Dataset `id`'s `count` frames, read a page at a time. */
export async function framesOf(
  api: Api,
  id: string,
  count: number,
  signal?: AbortSignal,
): Promise<Frame[]> {
  const all: Frame[] = []
  for (let from = 0; from < count; from += PAGE) {
    const page = await act(
      api,
      '/datasets/frames',
      { id, from, count: Math.min(PAGE, count - from) },
      { signal },
    )
    all.push(...page)
  }
  return all
}
