// The look's chooser (P4.11a′): the theme and the accent chosen, applied and kept; and its reset,
// back to the app's own look, which it can't be asked for while the look is that already.
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import { DEFAULT_LOOK, LOOK_KEY } from '../../ui/theme'
import { LOOK_HOST, type LookHost } from './look'
import LookChooser from './LookChooser.vue'

/** The chooser on a fake host, the look kept as `kept`. */
function chooser(kept?: string) {
  const storage = new Map<string, string>(kept === undefined ? [] : [[LOOK_KEY, kept]])
  const root = document.createElement('html')
  const host: LookHost = {
    kept: { read: (key) => storage.get(key), keep: (key, value) => storage.set(key, value) },
    computer: { scheme: () => 'light', onScheme: () => () => undefined },
    root,
  }
  const strings = createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: { look: { reset: 'reset' } } },
    missingWarn: false,
    fallbackWarn: false,
  })
  const shown = mount(LookChooser, {
    global: { plugins: [createPinia(), strings], provide: { [LOOK_HOST as symbol]: host } },
  })
  const selects = () => shown.findAll('select')
  const reset = () => shown.getComponent(Button)
  return {
    shown,
    storage,
    attributes: () => ({ ...root.dataset }),
    chosen: () => selects().map((one) => (one.element as HTMLSelectElement).value),
    async choose(theme: string, accent: string) {
      await selects()[0]!.setValue(theme)
      await selects()[1]!.setValue(accent)
    },
    resettable: () => reset().attributes('disabled') === undefined,
    async reset() {
      await reset().trigger('click')
    },
  }
}

describe("the look's chooser", () => {
  it('chooses the theme and the accent, applies them and keeps them', async () => {
    const at = chooser()
    expect(at.chosen()).toEqual([DEFAULT_LOOK.theme, DEFAULT_LOOK.accent])
    await at.choose('dark', 'fern')
    expect(at.attributes()).toEqual({ theme: 'dark', accent: 'fern' })
    expect(at.storage.get(LOOK_KEY)).toBe('{"theme":"dark","accent":"fern"}')
  })

  it('resets both to the app’s own look, kept, and waits while the look is that', async () => {
    const at = chooser('{"theme":"dark","accent":"harbor"}')
    expect(at.chosen()).toEqual(['dark', 'harbor'])
    expect(at.resettable()).toBe(true)
    await at.reset()
    expect(at.chosen()).toEqual([DEFAULT_LOOK.theme, DEFAULT_LOOK.accent])
    expect(at.attributes()).toEqual({ accent: DEFAULT_LOOK.accent })
    expect(JSON.parse(at.storage.get(LOOK_KEY) ?? 'null')).toEqual(DEFAULT_LOOK)
    expect(at.resettable()).toBe(false)
    // Either part chosen again, and it can be reset again.
    await at.choose(DEFAULT_LOOK.theme, 'violet')
    expect(at.resettable()).toBe(true)
    await at.choose('light', DEFAULT_LOOK.accent)
    expect(at.resettable()).toBe(true)
  })
})
