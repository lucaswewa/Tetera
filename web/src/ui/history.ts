// The history of what is edited as a whole (P4.09a, for a recipe; P4.10d‴, for a template too;
// OScope's ADR-0053): what it is now, what it was before, to undo, a hundred deep, and what was
// undone, to redo, until the next edit. An edit that changes nothing isn't one. No Vue in it.

/** How many edits back can be undone. */
export const DEPTH = 100

export interface History<T> {
  /** What it was, the latest last. */
  readonly past: readonly T[]
  readonly now: T
  /** What was undone, the next to redo first. */
  readonly future: readonly T[]
}

/** A history that starts at `now`. */
export const begun = <T>(now: T): History<T> => ({ past: [], now, future: [] })

/** `history` with `edit` done: the same history if the edit gave back what it was given. */
export function did<T>(history: History<T>, edit: (now: T) => T): History<T> {
  const next = edit(history.now)
  if (next === history.now) return history
  return { past: [...history.past, history.now].slice(-DEPTH), now: next, future: [] }
}

/** `history` one edit back; the same history at its start. */
export function undone<T>(history: History<T>): History<T> {
  if (history.past.length === 0) return history
  const before = history.past.at(-1) as T
  return { past: history.past.slice(0, -1), now: before, future: [history.now, ...history.future] }
}

/** `history` one edit on again; the same history with nothing undone. */
export function redone<T>(history: History<T>): History<T> {
  if (history.future.length === 0) return history
  const [next, ...rest] = history.future as [T, ...T[]]
  // What was undone came off the past: it never grows past DEPTH again.
  return { past: [...history.past, history.now], now: next, future: rest }
}
