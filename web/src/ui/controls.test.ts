// The five props every control takes (ADR-0038), held for each control alike: the fields, the
// two that toggle, and the buttons, which take three.
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import type { Component } from 'vue'
import { createI18n } from 'vue-i18n'
import Button from './Button.vue'
import Checkbox from './Checkbox.vue'
import IconButton from './IconButton.vue'
import NumberField from './NumberField.vue'
import Switch from './Switch.vue'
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

/** The two that toggle: a button in a role, read-only by `aria-readonly`, its state as v-model. */
describe.each([
  ['Checkbox', Checkbox, 'checkbox'],
  ['Switch', Switch, 'switch'],
] as const)('%s', (_, control, role) => {
  const show = (props: Record<string, unknown>) =>
    mount(control, { props: { modelValue: false, ...props } }).get(`[role="${role}"]`)

  it('takes the five props', () => {
    const plain = show({})
    expect(plain.attributes('id')).toMatch(/\S/)
    for (const name of ['aria-label', 'disabled', 'aria-readonly', 'aria-invalid']) {
      expect(plain.attributes(name), name).toBeUndefined()
    }
    expect(show({ id: 'it' }).attributes('id')).toBe('it')
    expect(show({ label: 'Its name' }).attributes('aria-label')).toBe('Its name')
    expect(show({ disabled: true }).attributes('disabled')).toBeDefined()
    expect(show({ invalid: true }).attributes('aria-invalid')).toBe('true')
    const readonly = show({ readonly: true })
    expect(readonly.attributes('aria-readonly')).toBe('true')
    expect(readonly.attributes('disabled')).toBeUndefined()
    expect(readonly.attributes('tabindex')).toBeUndefined()
  })

  it('tells a new value as v-model', async () => {
    const mounted = mount(control, { props: { modelValue: false } })
    await mounted.get('button').trigger('click')
    expect(mounted.emitted('update:modelValue')).toEqual([[true]])
  })
})

/** The buttons: named by their label, pressed as `click`. */
describe.each([
  ['Button', Button, { label: 'Start' }],
  ['IconButton', IconButton, { label: 'Close', icon: 'close' }],
] as const)('%s', (_, control, needs) => {
  const show = (props: Record<string, unknown>) =>
    mount(control, { props: { ...needs, ...props } }).get('button')

  it('takes three of the five props, as a button is neither read-only nor invalid', () => {
    expect(show({ id: 'it' }).attributes('id')).toBe('it')
    expect(show({}).attributes('disabled')).toBeUndefined()
    expect(show({ disabled: true }).attributes('disabled')).toBeDefined()
    const name = show({})
    expect(name.attributes('aria-label') ?? name.text()).toBe(needs.label)
    expect(Object.keys(control.props ?? {})).not.toContain('readonly')
    expect(Object.keys(control.props ?? {})).not.toContain('invalid')
  })

  it('tells a press as click', async () => {
    const mounted = mount(control, { props: needs })
    await mounted.get('button').trigger('click')
    expect(mounted.emitted('click')).toHaveLength(1)
  })
})
