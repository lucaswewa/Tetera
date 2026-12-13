// Keys for a list of a recipe's parts that follow a part renamed (P4.09a′): its element is kept, and
// the focus in it, where a key of its name would make it anew. A name given up isn't kept, so a part
// that takes it later is a part of its own.

export interface Keys {
  /** The key of the part named `name`. */
  of: (name: string) => number
  /** The part named `from` is now `to`. */
  renamed: (from: string, to: string) => void
}

export function stableKeys(): Keys {
  const keys = new Map<string, number>()
  let next = 0
  const of = (name: string) => {
    let key = keys.get(name)
    if (key === undefined) keys.set(name, (key = next++))
    return key
  }
  return {
    of,
    renamed(from, to) {
      const key = of(from)
      keys.delete(from)
      keys.set(to, key)
    },
  }
}
