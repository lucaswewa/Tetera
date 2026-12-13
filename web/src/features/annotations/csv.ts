/**
 * A table's rows as CSV (RFC 4180, P4.10a), as the store writes a table's (`kinds::csv`): the
 * columns' names, then a line for each row, each ended by CR LF. A cell with no value is empty;
 * text that is empty, or holds a comma, a quote or a line's end, is in quotes, its quotes
 * doubled.
 */

/** A cell: a number, text, true or false, or nothing. */
export type Cell = number | string | boolean | null | undefined

function cell(value: Cell): string {
  if (value === null || value === undefined) return ''
  if (typeof value !== 'string') return String(value)
  return value === '' || /[",\r\n]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value
}

/** `columns` and `rows` as CSV. */
export function csv(columns: readonly string[], rows: readonly (readonly Cell[])[]): string {
  return [columns, ...rows].map((row) => row.map(cell).join(',') + '\r\n').join('')
}
