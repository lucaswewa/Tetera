// The browser's storage, for what the app keeps between visits (ADR-0035): a store reaches it
// through here, and a test hands the store a fake. A browser that won't keep, as a private
// window or a full or refused storage, is no error: what was chosen holds until the page goes.

/** What the app keeps, by key. */
export interface Kept {
  read(key: string): string | undefined
  keep(key: string, value: string): void
}

/** The browser's own `localStorage`. */
export const browserStorage: Kept = {
  read(key) {
    try {
      return localStorage.getItem(key) ?? undefined
    } catch {
      return undefined
    }
  },
  keep(key, value) {
    try {
      localStorage.setItem(key, value)
    } catch {
      // Not kept: the choice holds for this page only.
    }
  },
}
