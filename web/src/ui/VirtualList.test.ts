// The list that draws only the rows in view (P4.11c): over a hundred thousand rows, the window
// and a few beyond it drawn, each in its place and numbered for assistive technology; scrolled,
// the rows there; following, to the end as rows are added; scrolled away from the end and back,
// said so. Happy DOM lays nothing out, so the box's height and how far it scrolls are given.
import { flushPromises, mount } from '@vue/test-utils'
import { h } from 'vue'
import { afterEach, describe, expect, it } from 'vitest'
import VirtualList from './VirtualList.vue'

/** A row's height at the page's font size, px. */
const ROW = 1.75 * 16

const mounted: { unmount(): void }[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

/** The list of `count` rows, its box `tall` px, scrolled as `scrollTop` is set. */
function list(count: number, follow = false, tall = 280) {
  const shown = mount(VirtualList, {
    props: { count, follow, label: 'Records' },
    slots: { row: ({ index }: { index: number }) => h('span', `row ${String(index)}`) },
    attachTo: document.body,
  })
  mounted.push(shown)
  const box = shown.get('.virtual').element as HTMLElement
  let top = 0
  Object.defineProperties(box, {
    clientHeight: { configurable: true, get: () => tall },
    scrollHeight: { configurable: true, get: () => shown.props('count') * ROW },
    scrollTop: {
      configurable: true,
      get: () => top,
      set: (value: number) => {
        top = Math.max(0, Math.min(value, shown.props('count') * ROW - tall))
      },
    },
  })
  const drawn = () =>
    shown.findAll('[role="listitem"]').map((one) => Number(one.attributes('data-index')))
  return {
    shown,
    box,
    drawn,
    /** Scrolls the box to `px`, as a person does. */
    async scroll(px: number) {
      box.scrollTop = px
      await shown.get('.virtual').trigger('scroll')
      await flushPromises()
    },
  }
}

describe('a list of a hundred thousand rows', () => {
  it('draws only the window and a few beyond it, each in its place', async () => {
    const at = list(100_000)
    await at.scroll(0)
    // 280 px is ten rows; eight more below; none above the first.
    expect(at.drawn()).toEqual(Array.from({ length: 18 }, (_, i) => i))
    const rows = at.shown.get('[role="list"]')
    expect(rows.attributes('aria-label')).toBe('Records')
    expect(rows.attributes('style')).toContain('block-size: 175000rem')
    const first = at.shown.get('[data-index="0"]')
    expect(first.attributes('aria-setsize')).toBe('100000')
    expect(first.attributes('aria-posinset')).toBe('1')
    expect(first.text()).toBe('row 0')
    // Scrolled half way: the rows there, eight above and below.
    await at.scroll(50_000 * ROW)
    expect(at.drawn()).toEqual(Array.from({ length: 26 }, (_, i) => 49_992 + i))
    const row = at.shown.get('[data-index="50000"]')
    expect(row.attributes('style')).toContain('inset-block-start: 87500rem')
    expect(row.attributes('aria-posinset')).toBe('50001')
    // At the end: none past the last.
    await at.scroll(100_000 * ROW)
    expect(at.drawn().at(-1)).toBe(99_999)
    expect(at.drawn()[0]).toBe(99_990 - 8)
  })

  it('draws none when there are none, and all of a few', async () => {
    expect(list(0).drawn()).toEqual([])
    const at = list(3)
    await at.scroll(0)
    expect(at.drawn()).toEqual([0, 1, 2])
  })
})

describe('following', () => {
  it('keeps to the end as rows are added, and says when it is scrolled away and back', async () => {
    // The box's size is given after it is mounted, so it follows from the first row added.
    const at = list(100, true)
    await flushPromises()
    await at.shown.setProps({ count: 150 })
    await flushPromises()
    expect(at.box.scrollTop).toBe(150 * ROW - 280)
    expect(at.drawn().at(-1)).toBe(149)
    // Scrolled up: no longer following, and rows added leave it where it is.
    await at.scroll(10 * ROW)
    expect(at.shown.emitted('update:follow')).toEqual([[false]])
    await at.shown.setProps({ follow: false, count: 160 })
    await flushPromises()
    expect(at.box.scrollTop).toBe(10 * ROW)
    // A scroll that stays away says nothing more; back at the end, following again.
    await at.scroll(12 * ROW)
    expect(at.shown.emitted('update:follow')).toHaveLength(1)
    await at.scroll(160 * ROW)
    expect(at.shown.emitted('update:follow')).toEqual([[false], [true]])
    // Within half a row of the end is at it.
    await at.shown.setProps({ follow: true })
    await at.scroll(100 * ROW)
    await at.shown.setProps({ follow: false })
    await at.scroll(160 * ROW - 280 - ROW / 4)
    expect(at.shown.emitted('update:follow')).toEqual([[false], [true], [false], [true]])
  })

  it('starts at the end', async () => {
    // Every box's size given before it is mounted: its rows' height, and 280 px in view.
    const prototype = HTMLElement.prototype
    const sized = (box: HTMLElement) => box.classList.contains('virtual')
    Object.defineProperties(prototype, {
      clientHeight: {
        configurable: true,
        get(this: HTMLElement) {
          return sized(this) ? 280 : 0
        },
      },
      scrollHeight: {
        configurable: true,
        get(this: HTMLElement) {
          return sized(this) ? Number(this.firstElementChild?.getAttribute('data-count')) * ROW : 0
        },
      },
    })
    try {
      const shown = mount(VirtualList, {
        props: { count: 100, follow: true, label: 'Records' },
        slots: { row: ({ index }: { index: number }) => h('span', `row ${String(index)}`) },
        attachTo: document.body,
      })
      mounted.push(shown)
      await flushPromises()
      const drawn = shown
        .findAll('[role="listitem"]')
        .map((one) => Number(one.attributes('data-index')))
      expect(drawn.at(-1)).toBe(99)
      expect(drawn).not.toContain(0)
    } finally {
      Reflect.deleteProperty(prototype, 'clientHeight')
      Reflect.deleteProperty(prototype, 'scrollHeight')
    }
  })

  it('goes to the end when asked again', async () => {
    const at = list(100)
    await at.scroll(0)
    await at.shown.setProps({ follow: true })
    await flushPromises()
    expect(at.box.scrollTop).toBe(100 * ROW - 280)
  })
})
