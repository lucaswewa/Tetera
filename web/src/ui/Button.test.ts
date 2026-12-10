import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import Button from './Button.vue'

const show = (props: Record<string, unknown> = {}) =>
  mount(Button, { props: { label: 'Start', ...props } }).get('button')

describe('a button', () => {
  it('is of its kind, outlined unless asked', () => {
    expect(show().classes()).toEqual(['button', 'outlined'])
    for (const kind of ['primary', 'outlined', 'danger', 'bare']) {
      expect(show({ kind }).classes(), kind).toContain(kind)
    }
  })

  it('shows its label as its text, and an icon before it says nothing more', () => {
    const plain = show()
    expect(plain.text()).toBe('Start')
    expect(plain.find('svg').exists()).toBe(false)
    const iconned = show({ icon: 'check' })
    expect(iconned.text()).toBe('Start')
    expect(iconned.element.firstElementChild?.tagName.toLowerCase()).toBe('svg')
    expect(iconned.get('svg').attributes('aria-hidden')).toBe('true')
    expect(iconned.attributes('aria-label')).toBeUndefined()
  })

  it("is a button, not a form's submit, unless asked", () => {
    expect(show().attributes('type')).toBe('button')
    expect(show({ type: 'submit' }).attributes('type')).toBe('submit')
  })

  it('tells each press with its event, and a disabled one none', async () => {
    const mounted = mount(Button, { props: { label: 'Start' } })
    await mounted.get('button').trigger('click')
    await mounted.get('button').trigger('click')
    expect(mounted.emitted('click')).toHaveLength(2)
    expect(mounted.emitted('click')?.[0]?.[0]).toBeInstanceOf(MouseEvent)
    const disabled = mount(Button, { props: { label: 'Start', disabled: true } })
    disabled.get('button').element.click()
    expect(disabled.emitted('click')).toBeUndefined()
  })
})
