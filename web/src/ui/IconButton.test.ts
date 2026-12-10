import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import IconButton from './IconButton.vue'
import { ICONS } from './icons'

const show = (props: Record<string, unknown> = {}) =>
  mount(IconButton, { props: { icon: 'close', label: 'Close', ...props } }).get('button')

describe('an icon button', () => {
  it('is named by its label alone: no text, and its icon says nothing', () => {
    const button = show()
    expect(button.attributes('aria-label')).toBe('Close')
    expect(button.text()).toBe('')
    const svg = button.get('svg')
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(svg.attributes('aria-label')).toBeUndefined()
    expect(button.findAll('path').map((p) => p.attributes('d'))).toEqual(ICONS.close.paths)
  })

  it('is one control square, bare unless asked, and a button, not a submit', () => {
    const button = show()
    expect(button.classes()).toEqual(['button', 'alone', 'bare'])
    expect(show({ kind: 'primary' }).classes()).toContain('primary')
    expect(button.attributes('type')).toBe('button')
  })

  it('tells a press, and a disabled one none', async () => {
    const mounted = mount(IconButton, { props: { icon: 'close', label: 'Close' } })
    await mounted.get('button').trigger('click')
    expect(mounted.emitted('click')).toHaveLength(1)
    const disabled = mount(IconButton, { props: { icon: 'close', label: 'Close', disabled: true } })
    disabled.get('button').element.click()
    expect(disabled.emitted('click')).toBeUndefined()
  })
})
