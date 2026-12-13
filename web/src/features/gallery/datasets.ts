// A project's datasets as the Gallery shows them (P4.08a′): those that match what is searched for,
// sorted; and where a key takes the focus among their cards. No Vue in it.
import type { components } from '../../api/schema'

export type Project = components['schemas']['datasets_projects_value'][number]
export type Dataset = components['schemas']['datasets_list_output'][number]

/** How the cards may be sorted. */
export const SORTS = ['newest', 'name', 'size'] as const
export type Sort = (typeof SORTS)[number]

const NAMES = new Intl.Collator('en', { numeric: true, sensitivity: 'base' })

/** How each sort orders two; the newest first is the order the server lists them in. */
const ORDERS: Readonly<Record<Sort, (a: Dataset, b: Dataset) => number>> = {
  newest: () => 0,
  name: (a, b) => NAMES.compare(a.name, b.name),
  size: (a, b) => b.bytes - a.bytes,
}

/** Those of `datasets` with each of `search`'s words in their name or their kind, as `kind` says
 * it, in any case; sorted by `sort`, those it can't tell apart the newest first. */
export function found(
  datasets: readonly Dataset[],
  search: string,
  sort: Sort,
  kind: (dataset: Dataset) => string,
): Dataset[] {
  const words = search.toLowerCase().split(/\s+/)
  const matches = (one: Dataset) => {
    const text = `${one.name} ${kind(one)}`.toLowerCase()
    return words.every((word) => text.includes(word))
  }
  return datasets.filter(matches).sort(ORDERS[sort])
}

/** Where `key` takes the focus from card `at` of `count`, laid out `columns` to a row: itself, if
 * there is none there, and nothing for a key that isn't a move. */
export function moved(key: string, at: number, count: number, columns: number): number | undefined {
  const last = count - 1
  const row = (card: number) => Math.floor(card / columns)
  const moves: Readonly<Record<string, number>> = {
    ArrowLeft: at - 1,
    ArrowRight: at + 1,
    ArrowUp: at - columns,
    // Into a last row too short to have one under it: its last.
    ArrowDown: row(at) < row(last) ? Math.min(at + columns, last) : at,
    Home: 0,
    End: last,
  }
  const to = moves[key]
  if (to === undefined) return undefined
  return to < 0 || to > last ? at : to
}
