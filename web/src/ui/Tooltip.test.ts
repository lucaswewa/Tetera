// The tooltip's own keys need a browser, which the choosers' spec gives them; here, what it does
// to the control it is around, and the icon button that wears one.
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { h } from 'vue'
import IconButton from './IconButton.vue'
import Tooltip from './Tooltip.vue'

describe('a tooltip', () => {
  it('draws nothing of its own around its control, until it shows', () => {
    const tip = mount(Tooltip, {
      props: { text: 'Takes a picture' },
      slots: { default: () => h('button', { type: 'button' }, 'Capture') },
      attachTo: document.body,
    })
    // The control alone: no element of the tooltip's around it.
    expect(
      tip
        .html()
        .replace(/<!--[^>]*-->/g, '')
        .trim(),
    ).toMatch(/^<button[^<]*>Capture<\/button>$/)
    expect(document.querySelector('.ui-tooltip')).toBeNull()
    tip.unmount()
  })
})

describe("an icon button's tooltip", () => {
  it('passes on to the button what a page puts on it, a press too', async () => {
    let pressed = 0
    const button = mount(IconButton, {
      props: { icon: 'close', label: 'Close', onClick: () => (pressed += 1) },
      attrs: { 'data-control': 'close', title: 'kept' },
    })
    const element = button.get('button')
    expect(element.attributes('data-control')).toBe('close')
    expect(element.attributes('title')).toBe('kept')
    await element.trigger('click')
    expect(pressed).toBe(1)
    expect(element.attributes('aria-label')).toBe('Close')
    expect(element.attributes('aria-describedby')).toBeUndefined()
  })

  it('shows above its button, or on the side asked for', () => {
    const side = (props: Record<string, unknown>) =>
      mount(IconButton, { props: { icon: 'close', label: 'Close', ...props } })
        .getComponent(Tooltip)
        .props('side')
    expect(side({})).toBe('top')
    expect(side({ side: 'left' })).toBe('left')
  })
})
