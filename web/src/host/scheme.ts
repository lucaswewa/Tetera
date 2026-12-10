// The computer's colour scheme, light or dark, and its changes while the page is open (Media
// Queries 5's `prefers-color-scheme`, through CSSOM View's `matchMedia()`).

export type Scheme = 'light' | 'dark'

/** The computer's scheme, and a way to follow it. */
export interface Computer {
  scheme(): Scheme
  /** Calls `listener` with each new scheme; returns what stops it. */
  onScheme(listener: (scheme: Scheme) => void): () => void
}

const DARK = '(prefers-color-scheme: dark)'

/** The browser's own. */
export const browserComputer: Computer = {
  scheme: () => (matchMedia(DARK).matches ? 'dark' : 'light'),
  onScheme(listener) {
    const query = matchMedia(DARK)
    const changed = () => listener(query.matches ? 'dark' : 'light')
    query.addEventListener('change', changed)
    return () => query.removeEventListener('change', changed)
  },
}
