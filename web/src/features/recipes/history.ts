// A recipe's history (P4.09a; OScope's ADR-0053): the recipe now, those before it to undo, a
// hundred deep, and those undone to redo, until the next edit. An edit that changes nothing isn't
// one. No Vue in it.
import type { Recipe } from './recipe'

/** How many recipes back can be undone. */
export const DEPTH = 100

export interface History {
  /** The recipes before, the latest last. */
  readonly past: readonly Recipe[]
  readonly now: Recipe
  /** The recipes undone, the next to redo first. */
  readonly future: readonly Recipe[]
}

/** A history that starts at `recipe`. */
export const begun = (recipe: Recipe): History => ({ past: [], now: recipe, future: [] })

/** `history` with `edit` done: the same history if the edit gave back the same recipe. */
export function did(history: History, edit: (recipe: Recipe) => Recipe): History {
  const next = edit(history.now)
  if (next === history.now) return history
  return { past: [...history.past, history.now].slice(-DEPTH), now: next, future: [] }
}

/** `history` one recipe back; the same history at its start. */
export function undone(history: History): History {
  const before = history.past.at(-1)
  if (before === undefined) return history
  return { past: history.past.slice(0, -1), now: before, future: [history.now, ...history.future] }
}

/** `history` one recipe on again; the same history with nothing undone. */
export function redone(history: History): History {
  const [next, ...rest] = history.future
  if (next === undefined) return history
  // What was undone came off the past: it never grows past DEPTH again.
  return { past: [...history.past, history.now], now: next, future: rest }
}
