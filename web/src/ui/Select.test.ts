import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { h, nextTick } from 'vue'
import Field from './Field.vue'
import Select from './Select.vue'

const OPTIONS = [
  { value: 'a', label: 'Apple' },
  { value: 'b', label: 'Banana' },
  { value: 'c', label: 'Cherry', disabled: true },
]

const mounted: { unmount: () => void }[] = []
afterEach(() => mounted.splice(0).forEach((m) => m.unmount()))

function show(props: Record<string, unknown> = {}) {
  const select = mount(Select, {
    props: {
      options: OPTIONS,
      modelValue: 'a',
      'onUpdate:modelValue': (value: string) => select.setProps({ modelValue: value }),
      ...props,
    },
    attachTo: document.body,
  })
  mounted.push(select)
  return select
}

const listbox = () => document.querySelector('[role="listbox"]')

describe('a select', () => {
  it("shows the chosen option's label, written from its own options, or its placeholder", async () => {
    const select = show()
    const field = select.get('[role="combobox"]')
    expect(field.text()).toBe('Apple')
    await select.setProps({ modelValue: 'b' })
    expect(field.text()).toBe('Banana')
    await select.setProps({ modelValue: '', placeholder: 'Choose one' })
    expect(field.text()).toBe('Choose one')
    expect(field.find('.placeholder').exists()).toBe(true)
  })

  it('opens on Enter, and a read-only one is reached and does not', async () => {
    const select = show()
    await select.get('[role="combobox"]').trigger('keydown', { key: 'Enter' })
    await nextTick()
    expect(listbox()).not.toBeNull()
    expect(listbox()?.querySelectorAll('[role="option"]').length).toBe(3)
    select.unmount()
    mounted.pop()

    const readonly = show({ readonly: true })
    const field = readonly.get('[role="combobox"]')
    expect(field.attributes('aria-readonly')).toBe('true')
    expect(field.attributes('disabled')).toBeUndefined()
    for (const key of ['Enter', ' ', 'ArrowDown']) {
      await field.trigger('keydown', { key })
      await nextTick()
      expect(listbox(), key).toBeNull()
    }
  })

  it('in a field, is labelled and described by it, and invalid by its error', () => {
    const field = mount(Field, {
      props: { label: 'Fruit', hint: 'For the slide', error: 'Not in season' },
      slots: { default: () => h(Select, { options: OPTIONS, label: 'Ignored in a field' }) },
    })
    const select = field.get('[role="combobox"]')
    expect(field.get('label').attributes('for')).toBe(select.attributes('id'))
    expect(select.attributes('aria-label')).toBeUndefined()
    expect(select.attributes('aria-describedby')).toBe(
      `${field.get('.hint').attributes('id')} ${field.get('.error').attributes('id')}`,
    )
    expect(select.attributes('aria-invalid')).toBe('true')
  })
})
