import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h } from 'vue'
import { createI18n } from 'vue-i18n'
import { readRules, rootTokens } from '../../ui/css'
import { ICON_NAMES } from '../../ui/icons'
import { ACCENTS } from '../../ui/theme'
import tokensCss from '../../ui/tokens.css?raw'
import GalleryPage from './GalleryPage.vue'

const CHOOSER = defineComponent({ render: () => h('p', { class: 'chooser' }, 'the chooser') })
/** Strings as their keys: a feature's test doesn't reach for the app's (ADR-0035). */
const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: {} },
    missingWarn: false,
    fallbackWarn: false,
  })
const show = (props = {}) => mount(GalleryPage, { props, global: { plugins: [keys()] } })

describe('the gallery', () => {
  it('shows every token in the stylesheet, by its name', () => {
    const text = show().text()
    const names = [...rootTokens(readRules(tokensCss)).keys()]
    expect(names.length).toBeGreaterThan(60)
    expect(names.filter((name) => !text.includes(name))).toEqual([])
  })

  it('draws each colour token as a swatch of itself', () => {
    const chips = show().findAll('.swatch')
    expect(chips.length).toBeGreaterThan(25)
    for (const chip of chips) {
      const name = chip.find('code').text()
      expect(chip.find('.chip').attributes('style')).toContain(`var(${name})`)
    }
  })

  it('shows each accent in its own, and every icon', () => {
    const page = show()
    const accents = page.findAll('.accent')
    expect(accents.map((a) => a.attributes('data-accent'))).toEqual([...ACCENTS])
    expect(accents.map((a) => a.find('.fill').text())).toEqual(
      ACCENTS.map((a) => `look.accents.${a}`),
    )
    expect(page.findAll('.icons code').map((c) => c.text())).toEqual(ICON_NAMES)
    expect(page.findAll('.icons svg').length).toBe(ICON_NAMES.length)
  })

  it("shows the look's chooser the app gives it, and none without", () => {
    expect(show({ chooser: CHOOSER }).find('.chooser').text()).toBe('the chooser')
    expect(show().text()).not.toContain('gallery.look')
  })
})
