import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import ControlsPage from './ControlsPage.vue'

/** Strings as their keys, but for the value shown, which the test reads. */
const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: { controlsPage: { value: 'is {value}' } } },
    missingWarn: false,
    fallbackWarn: false,
  })

const show = () => mount(ControlsPage, { global: { plugins: [keys()] } })

describe("the gallery's controls page", () => {
  it('shows each control in each state, in a field, and alone', () => {
    const page = show()
    const at = (name: string) => page.get(`[data-control="${name}"] input`)
    for (const kind of ['text', 'number']) {
      expect(at(`${kind}-enabled`).attributes('disabled')).toBeUndefined()
      expect(at(`${kind}-disabled`).attributes('disabled')).toBeDefined()
      expect(at(`${kind}-readonly`).attributes('readonly')).toBeDefined()
      expect(at(`${kind}-invalid`).attributes('aria-invalid')).toBe('true')
      expect(at(`${kind}-alone`).attributes('aria-label')).toBe(
        kind === 'text' ? 'controlsPage.search' : 'controlsPage.zoom',
      )
    }
    expect(page.findAll('[data-control] input').length).toBe(10)
    expect(page.findAll('label').length).toBe(8)
  })

  it("shows each control's value beside it, as it changes", async () => {
    const page = show()
    const shown = (name: string) => page.get(`[data-control="${name}"] output`).text()
    expect(shown('number-enabled')).toBe('is 10')
    await page.get('[data-control="text-enabled"] input').setValue('Slide 4')
    expect(shown('text-enabled')).toBe('is "Slide 4"')
    const number = page.get('[data-control="number-enabled"] input')
    await number.setValue('12.5')
    await number.trigger('keydown', { key: 'Enter' })
    expect(shown('number-enabled')).toBe('is 12.5')
  })
})
