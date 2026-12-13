/**
 * The measurements' table (P4.10a″): a row a shape, as the `workspace` Thing measures it. Its
 * label and kind; its length and area, in µm where the dataset's pixel is known, in pixels where
 * it isn't; the pixels its intensity is of, and each channel's mean and deviation; and the count
 * of a table's points in it, when one is counted. As CSV, the same rows, their numbers whole.
 */
import type { Output } from '../../api/actions'
import { csv, type Cell } from './csv'
import type { Shape } from './shapes'

/** A shape's measures, as the server gives them. */
export type Measured = Output<'/workspace/measure'>[number]

/** What a column holds, with its channel, from 1, for a channel's. */
export type Column =
  | { readonly of: 'label' | 'kind' | 'length' | 'area' | 'pixels' | 'count' }
  | { readonly of: 'mean' | 'std'; readonly channel: number }

/** The table: its columns, a row of cells a shape, and whether its lengths are in µm. */
export interface Table {
  readonly columns: readonly Column[]
  readonly rows: readonly (readonly Cell[])[]
  readonly um: boolean
}

/** `shapes` as `measured`, a row each: in µm if `um`, the dataset's pixel being known; a table's
 * points counted if `counting`. */
export function tableOf(
  shapes: readonly Shape[],
  measured: readonly Measured[],
  { um, counting }: { um: boolean; counting: boolean },
): Table {
  const channels = Math.max(0, ...measured.map(({ intensity }) => intensity.length))
  const each = Array.from({ length: channels }, (_, k) => k + 1)
  const columns: Column[] = [
    { of: 'label' },
    { of: 'kind' },
    { of: 'length' },
    { of: 'area' },
    { of: 'pixels' },
    ...each.flatMap((channel): Column[] => [
      { of: 'mean', channel },
      { of: 'std', channel },
    ]),
    ...(counting ? [{ of: 'count' } as const] : []),
  ]
  const rows = measured.map((one, k): Cell[] => {
    const shape = shapes[k]
    return [
      shape?.label ?? '',
      shape?.at.shape ?? '',
      um ? one.length_um : one.length_px,
      um ? one.area_um2 : one.area_px,
      one.pixels,
      ...each.flatMap((channel) => {
        const of = one.intensity[channel - 1]
        return [of?.mean, of?.std]
      }),
      ...(counting ? [one.count] : []),
    ]
  })
  return { columns, rows, um }
}

/** A column's name in the CSV. */
export function nameOf(column: Column, table: Table, channels: number): string {
  const { um } = table
  switch (column.of) {
    case 'length':
      return um ? 'length_um' : 'length_px'
    case 'area':
      return um ? 'area_um2' : 'area_px'
    case 'mean':
    case 'std':
      return channels > 1 ? `${column.of}_${column.channel}` : column.of
    default:
      return column.of
  }
}

/** How many channels `table` has columns for. */
export const channelsOf = (table: Table) => table.columns.filter(({ of }) => of === 'mean').length

/** `table` as CSV. */
export function tableCsv(table: Table): string {
  const channels = channelsOf(table)
  return csv(
    table.columns.map((column) => nameOf(column, table, channels)),
    table.rows,
  )
}
