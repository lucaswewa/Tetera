// The five props every control takes (ADR-0038), held for each control alike.
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import type { Component } from 'vue'
import { createI18n } from 'vue-i18n'
import NumberField from './NumberField.vue'
import TextField from './TextField.vue'

const keys = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: { en: {} },
    missingWarn: false,
    fallbackWarn: false,
  })

/** Each control, with a value, and how it tells a new one. */
const CONTROLS: [string, Component, unknown, (input: HTMLInputElement) => Promise<void> | void][] =
  [
    ['TextField', TextField, 'a', () => undefined],
    [
      'NumberField',
      NumberField,
      1,
      (input) => {
        input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }))
      },
    ],
  ]

describe.each(CONTROLS)('%s', (_, control, value, commit) => {
  const show = (props: Record<string, unknown>) =>
    mount(control, { props: { modelValue: value, ...props }, global: { plugins: [keys()] } }).get(
      'input',
    )

  it('takes the five props', () => {
    const plain = show({})
    expect(plain.attributes('id')).toMatch(/\S/)
    for (const name of ['aria-label', 'disabled', 'readonly', 'aria-invalid']) {
      expect(plain.attributes(name), name).toBeUndefined()
    }
    expect(show({ id: 'it' }).attributes('id')).toBe('it')
    expect(show({ label: 'Its name' }).attributes('aria-label')).toBe('Its name')
    expect(show({ disabled: true }).attributes('disabled')).toBeDefined()
    expect(show({ invalid: true }).attributes('aria-invalid')).toBe('true')
    const readonly = show({ readonly: true })
    expect(readonly.attributes('readonly')).toBeDefined()
    // Still reached by keyboard: not disabled, not taken out of the tab order.
    expect(readonly.attributes('disabled')).toBeUndefined()
    expect(readonly.attributes('tabindex')).toBeUndefined()
  })

  it('tells a new value as v-model', async () => {
    const mounted = mount(control, { props: { modelValue: value }, global: { plugins: [keys()] } })
    const input = mounted.get('input')
    await input.setValue(typeof value === 'number' ? '2' : 'b')
    await commit(input.element)
    expect(mounted.emitted('update:modelValue')?.at(-1)).toEqual([
      typeof value === 'number' ? 2 : 'b',
    ])
  })
})
