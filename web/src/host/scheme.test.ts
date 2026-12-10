import { describe, expect, it, vi } from 'vitest'
import { browserComputer } from './scheme'

/** A `matchMedia` whose dark query matches as `dark` says, and tells its listeners. */
function fakeMedia(dark: boolean) {
  const listeners = new Set<() => void>()
  const query = {
    get matches() {
      return dark
    },
    addEventListener: (_: string, f: () => void) => listeners.add(f),
    removeEventListener: (_: string, f: () => void) => listeners.delete(f),
  }
  vi.stubGlobal('matchMedia', (q: string) => {
    expect(q).toBe('(prefers-color-scheme: dark)')
    return query
  })
  return {
    set(now: boolean) {
      dark = now
      for (const f of listeners) f()
    },
    listeners,
  }
}

describe("the computer's scheme", () => {
  it('is read, followed as it changes, and no longer once stopped', () => {
    const media = fakeMedia(true)
    expect(browserComputer.scheme()).toBe('dark')
    const seen: string[] = []
    const stop = browserComputer.onScheme((scheme) => seen.push(scheme))
    media.set(false)
    media.set(true)
    stop()
    media.set(false)
    expect(seen).toEqual(['light', 'dark'])
    expect(media.listeners.size).toBe(0)
    expect(browserComputer.scheme()).toBe('light')
    vi.unstubAllGlobals()
  })
})
