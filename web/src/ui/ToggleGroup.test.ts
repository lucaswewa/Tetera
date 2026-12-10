import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { h } from 'vue'
import Field from './Field.vue'
import ToggleGroup from './ToggleGroup.vue'

const OPTIONS = [
  { value: 'one', label: 'One', icon: 'check' as const },
  { value: 'two', label: 'Two' },
]

function show(props: Record<string, unknown> = {}) {
  const group = mount(ToggleGroup, {
    props: {
      options: OPTIONS,
      modelValue: 'one',
      'onUpdate:modelValue': (value: string) => group.setProps({ modelValue: value }),
      ...props,
    },
  })
  return group
}

describe('a toggle group', () => {
  it('is a group of buttons, the chosen one pressed, an icon before a label if asked', () => {
    const group = show()
    expect(group.find('[role="group"]').exists()).toBe(true)
    const buttons = group.findAll('button')
    expect(buttons.map((b) => b.text())).toEqual(['One', 'Two'])
    expect(buttons.map((b) => b.attributes('aria-pressed'))).toEqual(['true', 'false'])
    expect(buttons[0]?.get('svg').attributes('aria-hidden')).toBe('true')
    expect(buttons[1]?.find('svg').exists()).toBe(false)
  })

  it('takes a press as its value, and a press on the chosen one as nothing new', async () => {
    const group = show()
    await group.findAll('button')[1]?.trigger('click')
    expect(group.props('modelValue')).toBe('two')
    await group.findAll('button')[1]?.trigger('click')
    expect(group.props('modelValue')).toBe('two')
    expect(group.emitted('update:modelValue')).toEqual([['two']])
  })

  it('read-only, is reached and a press changes nothing; disabled, is passed over', async () => {
    const readonly = show({ readonly: true })
    expect(readonly.get('[role="group"]').attributes('data-readonly')).toBe('')
    expect(readonly.findAll('button').every((b) => b.attributes('disabled') === undefined)).toBe(
      true,
    )
    await readonly.findAll('button')[1]?.trigger('click')
    expect(readonly.emitted('update:modelValue')).toBeUndefined()
    const disabled = show({ disabled: true })
    expect(disabled.findAll('button').every((b) => b.attributes('disabled') !== undefined)).toBe(
      true,
    )
  })

  it("in a field, is named by the label's id, as a group can't be a label's for", () => {
    const field = mount(Field, {
      props: { label: 'Binning', hint: 'Pixels read as one', error: 'Too coarse' },
      slots: { default: () => h(ToggleGroup, { options: OPTIONS, label: 'Ignored in a field' }) },
    })
    const group = field.get('[role="group"]')
    expect(group.attributes('aria-labelledby')).toBe(field.get('label').attributes('id'))
    expect(group.attributes('aria-label')).toBeUndefined()
    expect(group.attributes('aria-describedby')).toBe(
      `${field.get('.hint').attributes('id')} ${field.get('.error').attributes('id')}`,
    )
    expect(group.attributes('aria-invalid')).toBe('true')
    const alone = show({ label: 'Binning' }).get('[role="group"]')
    expect(alone.attributes('aria-label')).toBe('Binning')
    expect(alone.attributes('aria-labelledby')).toBeUndefined()
  })
})
