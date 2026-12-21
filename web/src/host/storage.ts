// The browser's storage, for what the app keeps between visits (ADR-0035): a store reaches it
// through here, and a test hands the store a fake. A browser that won't keep, as a private
// window or a full or refused storage, is no error: what was chosen holds until the page goes.
import { inject, type InjectionKey } from 'vue'

/** What the app keeps, by key. */
export interface Kept {
  read(key: string): string | undefined
  keep(key: string, value: string): void
}

/** What the app's features keep, as the app provides it (P5.06c). */
export const KEPT: InjectionKey<Kept> = Symbol('kept')

/** What the app keeps; the browser's own storage where the app provides none. */
export function useStorage(): Kept {
  return inject(KEPT, browserStorage)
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
