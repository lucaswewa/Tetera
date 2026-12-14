// What the page keeps of the volumes it has read (P4.10c, ADR-0042): each by a key, with its
// bytes, within a budget, 256 MiB by default; the one used least lately goes first, as another
// comes that wouldn't fit. One larger than the budget isn't kept.

/** The bytes kept at most. */
export const BUDGET = 256 * 2 ** 20

export class Kept<V> {
  /** What is kept, the one used least lately first. */
  readonly #all = new Map<string, { value: V; bytes: number }>()
  #used = 0

  constructor(readonly budget = BUDGET) {}

  /** The bytes kept. */
  get used(): number {
    return this.#used
  }

  /** How many are kept. */
  get size(): number {
    return this.#all.size
  }

  /** What is kept by `key`, now the one used last; undefined if nothing is. */
  get(key: string): V | undefined {
    const one = this.#all.get(key)
    if (one === undefined) return undefined
    this.#all.delete(key)
    this.#all.set(key, one)
    return one.value
  }

  /** Keeps `value`, of `bytes`, by `key`, in place of what was kept by it, letting go of the
   * least used lately until it fits: whether it is kept. */
  put(key: string, value: V, bytes: number): boolean {
    this.drop(key)
    if (bytes > this.budget) return false
    for (const [oldest, one] of this.#all) {
      if (this.#used + bytes <= this.budget) break
      this.#all.delete(oldest)
      this.#used -= one.bytes
    }
    this.#all.set(key, { value, bytes })
    this.#used += bytes
    return true
  }

  /** Lets go of what is kept by `key`, if anything is. */
  drop(key: string): void {
    const one = this.#all.get(key)
    if (one === undefined) return
    this.#all.delete(key)
    this.#used -= one.bytes
  }
}
