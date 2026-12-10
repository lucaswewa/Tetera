import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import Field from './Field.vue'
import TextField from './TextField.vue'

/** A field holding a text field, with the field's and the control's props. */
function inField(field: Record<string, unknown>, control: Record<string, unknown> = {}) {
  return mount(Field, {
    props: { label: 'Name', ...field },
    slots: { default: () => h(TextField, control) },
  })
}

describe('a field', () => {
  it("labels its control: the label's for is the control's id, and the control has no aria-label", () => {
    const field = inField({}, { label: 'Ignored in a field' })
    const input = field.get('input')
    expect(field.get('label').text()).toBe('Name')
    expect(field.get('label').attributes('for')).toBe(input.attributes('id'))
    expect(input.attributes('id')).toBeTruthy()
    expect(input.attributes('aria-label')).toBeUndefined()
  })

  it('follows an id the control is given, once the control has told it', async () => {
    const field = inField({}, { id: 'slide-name' })
    await nextTick()
    expect(field.get('input').attributes('id')).toBe('slide-name')
    expect(field.get('label').attributes('for')).toBe('slide-name')
  })

  it('describes its control by its hint and its error, and its error makes the control invalid', () => {
    const plain = inField({}).get('input')
    expect(plain.attributes('aria-describedby')).toBeUndefined()
    expect(plain.attributes('aria-invalid')).toBeUndefined()

    const hinted = inField({ hint: 'A name for the slide' })
    const hint = hinted.get('.hint')
    expect(hinted.get('input').attributes('aria-describedby')).toBe(hint.attributes('id'))
    expect(hinted.get('input').attributes('aria-invalid')).toBeUndefined()

    const wrong = inField({ hint: 'A name for the slide', error: 'No question mark' })
    const ids = [wrong.get('.hint').attributes('id'), wrong.get('.error').attributes('id')]
    expect(wrong.get('input').attributes('aria-describedby')).toBe(ids.join(' '))
    expect(wrong.get('input').attributes('aria-invalid')).toBe('true')
    expect(wrong.get('.error').text()).toBe('No question mark')
    expect(new Set([...ids, wrong.get('input').attributes('id')]).size).toBe(3)
  })

  it('follows its error as it comes and goes, and an empty one is none', async () => {
    const field = inField({ error: '' })
    expect(field.find('.error').exists()).toBe(false)
    await field.setProps({ error: 'No question mark' })
    expect(field.get('input').attributes('aria-invalid')).toBe('true')
    expect(field.get('input').attributes('aria-describedby')).toBe(
      field.get('.error').attributes('id'),
    )
    await field.setProps({ error: undefined })
    expect(field.get('input').attributes('aria-invalid')).toBeUndefined()
    expect(field.get('input').attributes('aria-describedby')).toBeUndefined()
  })

  it('gives each field its own ids', () => {
    const page = mount(
      defineComponent({
        setup: () => {
          const a = ref('')
          const b = ref('')
          return () => [
            h(Field, { label: 'A', hint: 'a' }, () => h(TextField, { modelValue: a.value })),
            h(Field, { label: 'B', hint: 'b' }, () => h(TextField, { modelValue: b.value })),
          ]
        },
      }),
    )
    const ids = page.findAll('[id]').map((e) => e.attributes('id'))
    // Each field's label, control and hint.
    expect(ids.length).toBe(6)
    expect(new Set(ids).size).toBe(6)
  })
})
