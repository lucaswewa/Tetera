import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import ShellRail, { type RailItem } from './ShellRail.vue'

const ITEMS: RailItem[] = [
  { name: 'one', label: 'One', icon: 'control', place: 'top' },
  { name: 'two', label: 'Two', icon: 'scan', place: 'top' },
  { name: 'three', label: 'Three', icon: 'settings', place: 'bottom' },
  { name: 'four', label: 'Four', icon: 'power', place: 'bottom' },
]

async function rail(chosen = 'two') {
  const empty = defineComponent({ render: () => h('p') })
  const router = createRouter({
    history: createMemoryHistory(),
    routes: ITEMS.map((item) => ({ path: `/${item.name}`, name: item.name, component: empty })),
  })
  await router.push(`/${chosen}`)
  const wrapper = mount(ShellRail, {
    props: { items: ITEMS, chosen, label: 'Tabs' },
    global: { plugins: [router] },
    attachTo: document.body,
  })
  const links = () => wrapper.findAll('a')
  const focused = () => links().findIndex((link) => link.element === document.activeElement)
  const stops = () => links().map((link) => link.attributes('tabindex'))
  return { wrapper, router, links, focused, stops }
}

describe("the rail's tabs", () => {
  it('are one toolbar of links, the chosen one the page and the one Tab stop, in two groups', async () => {
    const { wrapper, links, stops } = await rail()
    const toolbar = wrapper.get('[role="toolbar"]')
    expect(toolbar.attributes()).toMatchObject({
      'aria-orientation': 'vertical',
      'aria-label': 'Tabs',
    })
    expect(links().map((link) => link.text())).toEqual(['One', 'Two', 'Three', 'Four'])
    expect(links().map((link) => link.attributes('href'))).toEqual([
      '/one',
      '/two',
      '/three',
      '/four',
    ])
    expect(links().map((link) => link.attributes('aria-current'))).toEqual([
      undefined,
      'page',
      undefined,
      undefined,
    ])
    expect(stops()).toEqual(['-1', '0', '-1', '-1'])
    expect(wrapper.findAll('.top a')).toHaveLength(2)
    expect(wrapper.findAll('.bottom a')).toHaveLength(2)
  })

  it('moves along with the arrows, Home and End, round from end to end, and only with them', async () => {
    const { wrapper, links, focused, stops } = await rail()
    const toolbar = wrapper.get('[role="toolbar"]')
    links()[1]!.element.focus()
    const steps: [string, number][] = [
      ['ArrowDown', 2],
      ['ArrowRight', 3],
      ['ArrowDown', 0],
      ['ArrowUp', 3],
      ['ArrowLeft', 2],
      ['Home', 0],
      ['ArrowUp', 3],
      ['End', 3],
      ['ArrowDown', 0],
    ]
    for (const [key, to] of steps) {
      const pressed = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })
      links()[focused()]!.element.dispatchEvent(pressed)
      await flushPromises()
      expect(focused(), key).toBe(to)
      expect(pressed.defaultPrevented, key).toBe(true)
      expect(
        stops().filter((stop) => stop === '0'),
        key,
      ).toHaveLength(1)
      expect(stops()[to], key).toBe('0')
    }
    // Other keys, and the arrows with a modifier, are left to the browser.
    for (const pressed of [
      new KeyboardEvent('keydown', { key: 'a', bubbles: true, cancelable: true }),
      new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }),
      new KeyboardEvent('keydown', {
        key: 'ArrowDown',
        altKey: true,
        bubbles: true,
        cancelable: true,
      }),
      new KeyboardEvent('keydown', {
        key: 'ArrowDown',
        shiftKey: true,
        bubbles: true,
        cancelable: true,
      }),
      new KeyboardEvent('keydown', { key: 'End', ctrlKey: true, bubbles: true, cancelable: true }),
      new KeyboardEvent('keydown', { key: 'Home', metaKey: true, bubbles: true, cancelable: true }),
    ]) {
      toolbar.element.dispatchEvent(pressed)
      await flushPromises()
      expect(focused(), pressed.key).toBe(0)
      expect(pressed.defaultPrevented, pressed.key).toBe(false)
    }
  })

  it('keeps its stop where the focus went, then on the chosen tab once another is chosen', async () => {
    const { wrapper, router, links, stops } = await rail()
    await links()[3]!.trigger('focus')
    expect(stops()).toEqual(['-1', '-1', '-1', '0'])
    await links()[0]!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.name).toBe('one')
    await wrapper.setProps({ chosen: 'three' })
    expect(stops()).toEqual(['-1', '-1', '0', '-1'])
    expect(links()[2]!.attributes('aria-current')).toBe('page')
  })
})
