import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import ChoosersPage from './ChoosersPage.vue'

/** Strings as their keys, but for the value shown, which the test reads. */
const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: { choosersPage: { value: 'is {value}' } } },
    missingWarn: false,
    fallbackWarn: false,
  })

const show = () => mount(ChoosersPage, { global: { plugins: [keys()] } })

describe("the gallery's choosers page", () => {
  it('shows each chooser in each state, in a field, and alone', () => {
    const page = show()
    const select = (state: string) => page.get(`[data-control="select-${state}"] [role="combobox"]`)
    const group = (state: string) => page.get(`[data-control="toggle-${state}"] [role="group"]`)
    expect(select('enabled').text()).toBe('choosersPage.objectives.o10')
    expect(select('disabled').attributes('disabled')).toBeDefined()
    expect(select('readonly').attributes('aria-readonly')).toBe('true')
    expect(select('invalid').attributes('aria-invalid')).toBe('true')
    expect(select('alone').attributes('aria-label')).toBe('choosersPage.objective')
    expect(select('alone').text()).toBe('choosersPage.choose')
    expect(group('enabled').get('[aria-pressed="true"]').text()).toBe('choosersPage.binnings.b1')
    expect(group('disabled').get('button').attributes('disabled')).toBeDefined()
    expect(group('readonly').attributes('data-readonly')).toBe('')
    expect(group('invalid').attributes('aria-invalid')).toBe('true')
    expect(group('alone').attributes('aria-label')).toBe('choosersPage.binning')
  })

  it("shows a group's value as it changes, and names each tooltip's control", async () => {
    const page = show()
    await page.get('[data-control="toggle-enabled"] button:nth-child(3)').trigger('click')
    expect(page.get('[data-control="toggle-enabled"] output').text()).toBe('is "b4"')
    expect(page.get('[data-control="tooltip-button"]').text()).toBe('choosersPage.capture')
    expect(page.get('[data-control="tooltip-icon"]').attributes('aria-label')).toBe(
      'choosersPage.settings',
    )
    expect(page.get('[data-control="tooltip-close"]').attributes('aria-label')).toBe(
      'choosersPage.close',
    )
  })
})
