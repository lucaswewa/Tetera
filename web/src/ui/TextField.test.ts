import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import TextField from './TextField.vue'

describe('a text field', () => {
  it('shows its value, and tells each change as it is typed', async () => {
    const field = mount(TextField, { props: { modelValue: 'Slide 1', placeholder: 'A name' } })
    const input = field.get('input')
    expect(input.element.value).toBe('Slide 1')
    expect(input.attributes('placeholder')).toBe('A name')
    await input.setValue('Slide 12')
    expect(field.emitted('update:modelValue')).toEqual([['Slide 12']])
    await field.setProps({ modelValue: 'Slide 3' })
    expect(input.element.value).toBe('Slide 3')
  })

  it('is empty without a value', () => {
    expect(mount(TextField).get('input').element.value).toBe('')
  })
})
