import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { createApp, defineComponent } from 'vue'
import type { Scheme } from '../../host/scheme'
import { LOOK_KEY } from '../../ui/theme'
import { LOOK_HOST, useLook, type LookHost } from './look'

/** An app with nothing to show, for the store's pinia and the host it provides. */
const NOTHING = defineComponent({ render: () => null })

/** The look's store on a fake host: storage that keeps or doesn't, a computer, a root. */
function start(kept: string | undefined, computer: Scheme = 'light', keeps = true) {
  const storage = new Map<string, string>(kept === undefined ? [] : [[LOOK_KEY, kept]])
  const listeners = new Set<(scheme: Scheme) => void>()
  let now = computer
  const root = document.createElement('html')
  const host: LookHost = {
    kept: {
      read: (key) => storage.get(key),
      keep: (key, value) => {
        if (keeps) storage.set(key, value)
      },
    },
    computer: {
      scheme: () => now,
      onScheme: (listener) => {
        listeners.add(listener)
        return () => listeners.delete(listener)
      },
    },
    root,
  }
  const pinia = createPinia()
  createApp(NOTHING).provide(LOOK_HOST, host).use(pinia)
  return {
    look: useLook(pinia),
    storage,
    attributes: () => ({ ...root.dataset }),
    computer(scheme: Scheme) {
      now = scheme
      for (const listener of listeners) listener(scheme)
    },
  }
}

describe('the look', () => {
  it('starts from what was kept, applied to the root at once', () => {
    const { look, attributes } = start('{"theme":"dark","accent":"fern"}')
    expect([look.theme, look.accent, look.scheme]).toEqual(['dark', 'fern', 'dark'])
    expect(attributes()).toEqual({ theme: 'dark', accent: 'fern' })
  })

  it('starts from the default when nothing was kept, or nothing it offers', () => {
    for (const kept of [undefined, '{"theme":"sepia","accent":"teal"}', 'not json']) {
      const { look, attributes } = start(kept)
      expect([look.theme, look.accent], String(kept)).toEqual(['system', 'magenta'])
      expect(attributes()).toEqual({ accent: 'magenta' })
    }
  })

  it('applies a choice at once, and keeps the whole look, which a new page starts from', () => {
    const { look, storage, attributes } = start(undefined)
    look.choose({ accent: 'hunter' })
    expect(attributes()).toEqual({ accent: 'hunter' })
    expect(storage.get(LOOK_KEY)).toBe('{"theme":"system","accent":"hunter"}')
    look.choose({ theme: 'light' })
    expect(attributes()).toEqual({ theme: 'light', accent: 'hunter' })
    const again = start(storage.get(LOOK_KEY))
    expect([again.look.theme, again.look.accent]).toEqual(['light', 'hunter'])
    expect(again.attributes()).toEqual({ theme: 'light', accent: 'hunter' })
  })

  it("holds a choice for the page when the browser won't keep it", () => {
    const { look, storage, attributes } = start(undefined, 'light', false)
    look.choose({ theme: 'dark', accent: 'dusk' })
    expect([look.theme, look.accent]).toEqual(['dark', 'dusk'])
    expect(attributes()).toEqual({ theme: 'dark', accent: 'dusk' })
    expect(storage.size).toBe(0)
  })

  it('follows the computer under System, and not under a theme named', () => {
    const { look, computer, attributes } = start(undefined, 'light')
    expect(look.scheme).toBe('light')
    computer('dark')
    expect(look.scheme).toBe('dark')
    expect(attributes()).toEqual({ accent: 'magenta' })
    look.choose({ theme: 'light' })
    computer('dark')
    expect(look.scheme).toBe('light')
    look.choose({ theme: 'system' })
    expect(look.scheme).toBe('dark')
    computer('light')
    expect(look.scheme).toBe('light')
  })

  it('needs its host, and says so', () => {
    const pinia = createPinia()
    createApp(NOTHING).use(pinia)
    expect(() => useLook(pinia)).toThrow('the look needs its host')
  })
})
