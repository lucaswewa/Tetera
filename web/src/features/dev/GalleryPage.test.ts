import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { readRules, rootTokens } from '../../ui/css'
import { ICON_NAMES } from '../../ui/icons'
import { ACCENTS } from '../../ui/theme'
import tokensCss from '../../ui/tokens.css?raw'
import GalleryPage from './GalleryPage.vue'

/** Strings as their keys: a feature's test doesn't reach for the app's (ADR-0035). */
const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: {} },
    missingWarn: false,
    fallbackWarn: false,
  })
const show = () => mount(GalleryPage, { global: { plugins: [keys()] } })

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

  it('sends the reader to the Settings tab to choose the look, which moved there', () => {
    const link = show().find('.look a')
    expect(link.attributes('href')).toBe('#/settings/display')
    expect(link.text()).toBe('gallery.look')
    expect(show().find('select').exists()).toBe(false)
  })
})
