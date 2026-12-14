// A picture in deep zoom (P4.08b′), its wrapper by hand (`deepZoom.test.ts` tests the wrapper): the app's keys acting on it, a key with
// Ctrl, Alt or Meta left alone; and what lies over it (P4.10a′): each key given to it first, one it
// takes by preventing its default left alone, and a zoom about a point.
import { mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { h, nextTick } from 'vue'
import { API, type Api } from '../../api/client'
import DeepZoom from './DeepZoom.vue'

const wrapper = vi.hoisted(() => ({
  calls: [] as unknown[][],
  picked: (() => undefined) as (at: { x: number; y: number }, scale: number) => void,
}))
vi.mock('./deepZoom', () => ({
  openDeepZoom: (
    _element: HTMLElement,
    _api: unknown,
    told: {
      view: (view: unknown) => void
      shown: (size: unknown) => void
      picked: (at: { x: number; y: number }, scale: number) => void
    },
  ) => {
    wrapper.picked = told.picked
    told.view({ x: 1, y: 2, scale: 0.5 })
    told.shown({ width: 912, height: 608 })
    const call =
      (name: string) =>
      (...args: unknown[]) =>
        wrapper.calls.push([name, ...args])
    return {
      show: () => undefined,
      zoomBy: call('zoomBy'),
      zoomAt: call('zoomAt'),
      panBy: call('panBy'),
      home: call('home'),
      look: call('look'),
      close: () => undefined,
    }
  },
}))

const base = { key: 'frame', picture: { dataset: 'liver', frame: 0 }, opacity: 1 }

/** The picture, what lies over it taking each key `takes` names; and a key pressed on it. */
function zoomed(takes: string[] = []) {
  window.matchMedia = () => ({ matches: false }) as MediaQueryList
  let given: { zoomAt: (by: number, x: number, y: number) => void } | undefined
  const shown = mount(DeepZoom, {
    props: {
      label: 'Frame 1',
      base,
      layers: [],
      next: [],
      onKey: (event: KeyboardEvent) => {
        if (takes.includes(event.key)) event.preventDefault()
      },
    },
    slots: {
      default: (props: { zoomAt: (by: number, x: number, y: number) => void }) => {
        given = props
        return h('i', { class: 'over' })
      },
    },
    global: { provide: { [API as symbol]: {} as Api } },
  })
  const press = async (key: string, more: KeyboardEventInit = {}) => {
    await shown.trigger('keydown', { key, ...more })
  }
  return { shown, press, given: () => given! }
}

beforeEach(() => {
  wrapper.calls = []
})

describe('the picture', () => {
  it('acts on the app’s keys, and tells each first', async () => {
    const { shown, press } = zoomed()
    await press('+')
    await press('-')
    await press('0')
    await press('ArrowLeft')
    await press('ArrowDown')
    expect(wrapper.calls).toEqual([
      ['zoomBy', 1.5],
      ['zoomBy', 1 / 1.5],
      ['home'],
      ['panBy', -80, 0],
      ['panBy', 0, 80],
    ])
    expect(shown.emitted('key')!.map(([event]) => (event as KeyboardEvent).key)).toEqual([
      '+',
      '-',
      '0',
      'ArrowLeft',
      'ArrowDown',
    ])
  })

  it('leaves alone a key with Ctrl, Alt or Meta', async () => {
    const { shown, press } = zoomed()
    await press('+', { ctrlKey: true })
    await press('ArrowLeft', { altKey: true })
    await press('0', { metaKey: true })
    expect(wrapper.calls).toEqual([])
    expect(shown.emitted('key')).toBeUndefined()
  })

  it('leaves alone a key that what lies over it takes', async () => {
    const { press } = zoomed(['ArrowLeft'])
    await press('ArrowLeft')
    await press('ArrowRight')
    expect(wrapper.calls).toEqual([['panBy', 80, 0]])
  })

  it('gives what lies over it its place, and a zoom about a point', async () => {
    const { shown, given } = zoomed()
    await nextTick()
    expect(shown.find('.over').exists()).toBe(true)
    given().zoomAt(1.2, 30, 40)
    expect(wrapper.calls).toEqual([['zoomAt', 1.2, 30, 40]])
  })

  it('looks at a box of the picture, as the page that holds it asks', () => {
    const { shown } = zoomed()
    wrapper.calls.length = 0
    const box = { left: 1, top: 2, right: 3, bottom: 4 }
    ;(shown.vm as unknown as { look: (box: object) => void }).look(box)
    expect(wrapper.calls).toEqual([['look', box]])
  })

  it('tells where it was clicked, and at what scale', () => {
    const { shown } = zoomed()
    wrapper.picked({ x: 3, y: 4 }, 0.5)
    expect(shown.emitted('picked')).toEqual([[{ x: 3, y: 4 }, 0.5]])
  })
})
