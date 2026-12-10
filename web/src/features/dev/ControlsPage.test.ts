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
    for (const kind of ['checkbox', 'switch']) {
      const at = (state: string) => page.get(`[data-control="${kind}-${state}"] [role="${kind}"]`)
      expect(at('enabled').attributes('aria-checked')).toBe('false')
      expect(at('disabled').attributes('disabled')).toBeDefined()
      expect(at('readonly').attributes('aria-readonly')).toBe('true')
      expect(at('invalid').attributes('aria-invalid')).toBe('true')
      expect(at('alone').attributes('aria-label')).toBe(
        kind === 'checkbox' ? 'controlsPage.autofocus' : 'controlsPage.live',
      )
    }
    expect(page.findAll('[data-control] input').length).toBe(10)
    expect(
      page.findAll('[data-control] [role="checkbox"], [data-control] [role="switch"]').length,
    ).toBe(10)
    expect(page.findAll('label').length).toBe(16)
  })

  it('shows each kind of button, enabled and disabled, and the icon button, labelled', () => {
    const page = show()
    for (const kind of ['primary', 'outlined', 'danger', 'bare']) {
      const button = page.get(`[data-control="button-${kind}"]`)
      expect(button.classes(), kind).toContain(kind)
      expect(button.text()).toBe(`controlsPage.kinds.${kind}`)
      expect(button.attributes('disabled')).toBeUndefined()
      expect(
        page.get(`[data-control="button-${kind}-disabled"]`).attributes('disabled'),
      ).toBeDefined()
    }
    expect(page.get('[data-control="icon-button"]').attributes('aria-label')).toBe(
      'controlsPage.close',
    )
    expect(page.get('[data-control="icon-button-disabled"]').attributes('disabled')).toBeDefined()
    expect(page.findAll('button').length).toBe(20)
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
    await page.get('[data-control="checkbox-enabled"] button').trigger('click')
    expect(shown('checkbox-enabled')).toBe('is true')
    await page.get('[data-control="switch-alone"] button').trigger('click')
    expect(shown('switch-alone')).toBe('is false')
    await page.get('[data-control="button-danger"]').trigger('click')
    expect(page.get('[data-control="pressed"]').text()).toBe('is "danger"')
    await page.get('[data-control="icon-button"]').trigger('click')
    expect(page.get('[data-control="pressed"]').text()).toBe('is "close"')
  })
})
