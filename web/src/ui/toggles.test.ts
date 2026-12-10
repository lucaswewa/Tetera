// The checkbox and the switch (ADR-0038): reka-ui's, read-only by our own hand, and wired to a
// field as the fields are.
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { h, nextTick } from 'vue'
import Checkbox from './Checkbox.vue'
import Field from './Field.vue'
import Switch from './Switch.vue'
import { ICONS } from './icons'

describe.each([
  ['a checkbox', Checkbox, 'checkbox'],
  ['a switch', Switch, 'switch'],
] as const)('%s', (_, control, role) => {
  /** Mounted with its v-model bound, as a page binds it. */
  function bound(props: Record<string, unknown> = {}) {
    const mounted = mount(control, {
      props: {
        modelValue: false,
        'onUpdate:modelValue': (value: boolean) => mounted.setProps({ modelValue: value }),
        ...props,
      },
    })
    return mounted
  }

  it('is a button in its role, its state shown and said', async () => {
    const mounted = bound()
    const button = mounted.get(`[role="${role}"]`)
    expect(button.element.tagName.toLowerCase()).toBe('button')
    expect(button.attributes('type')).toBe('button')
    expect(button.attributes('aria-checked')).toBe('false')
    expect(button.attributes('data-state')).toBe('unchecked')
    await mounted.setProps({ modelValue: true })
    expect(button.attributes('aria-checked')).toBe('true')
    expect(button.attributes('data-state')).toBe('checked')
  })

  it('turns on a press, and back on another', async () => {
    const mounted = bound()
    await mounted.get('button').trigger('click')
    expect(mounted.props('modelValue')).toBe(true)
    await mounted.get('button').trigger('click')
    expect(mounted.props('modelValue')).toBe(false)
    expect(mounted.emitted('update:modelValue')).toEqual([[true], [false]])
  })

  it('read-only, is reached and says so, and a press changes nothing', async () => {
    const mounted = bound({ readonly: true, modelValue: true })
    const button = mounted.get('button')
    expect(button.attributes('aria-readonly')).toBe('true')
    expect(button.attributes('disabled')).toBeUndefined()
    await button.trigger('click')
    await button.trigger('keydown', { key: 'Enter' })
    expect(mounted.emitted('update:modelValue')).toBeUndefined()
    expect(button.attributes('aria-checked')).toBe('true')
  })

  it('disabled, changes on nothing', async () => {
    const mounted = bound({ disabled: true })
    mounted.get('button').element.dispatchEvent(new MouseEvent('click'))
    await nextTick()
    expect(mounted.emitted('update:modelValue')).toBeUndefined()
  })

  it('in a field, is labelled by it, described by its hint and error, and invalid by it', () => {
    const field = mount(Field, {
      props: { label: 'Autofocus', hint: 'Before each tile', error: 'Needs a map' },
      slots: { default: () => h(control, { label: 'Ignored in a field' }) },
    })
    const button = field.get(`[role="${role}"]`)
    expect(field.get('label').attributes('for')).toBe(button.attributes('id'))
    expect(button.attributes('aria-label')).not.toBe('Ignored in a field')
    expect(button.attributes('aria-describedby')).toBe(
      `${field.get('.hint').attributes('id')} ${field.get('.error').attributes('id')}`,
    )
    expect(button.attributes('aria-invalid')).toBe('true')
  })
})

describe("a checkbox's mark", () => {
  it('is the check, drawn only when checked, and says nothing more', async () => {
    const mounted = mount(Checkbox, { props: { modelValue: false } })
    expect(mounted.find('svg').exists()).toBe(false)
    await mounted.setProps({ modelValue: true })
    expect(mounted.findAll('path').map((p) => p.attributes('d'))).toEqual(ICONS.check.paths)
    expect(mounted.get('svg').attributes('aria-hidden')).toBe('true')
  })
})

describe('Enter', () => {
  it('turns a switch, as the pattern allows; a checkbox takes Space alone, held in Chromium', async () => {
    const mounted = mount(Switch, { props: { modelValue: false } })
    await mounted.get('button').trigger('keydown', { key: 'Enter' })
    expect(mounted.emitted('update:modelValue')).toEqual([[true]])
  })
})
