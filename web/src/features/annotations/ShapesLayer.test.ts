// The shapes over the picture (P4.10a′): each drawn where it is at the picture's zoom; each tool
// by the pointer and by the keys, in the frame's pixels at several zooms; the wheel zooming while
// drawing; a shape chosen, dragged, reshaped by a handle, nudged a frame's pixel, and removed. A
// drag's change ends as it is let go, and nudges' once the keys rest (P4.10a″).
import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useDrawing } from './drawing'
import type { Place, Point } from './shapes'
import ShapesLayer from './ShapesLayer.vue'
import type { Tool, View } from './tools'

const SIZE = { width: 400, height: 300 }
const BOX: Place = { shape: 'box', x: 10, y: 20, width: 30, height: 40 }
/** The layer's box on the page, CSS pixels. The tests' points are in it. */
const BOUNDS = { left: 50, top: 30, width: 200, height: 100 }

afterEach(() => {
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

/** The layer over a picture placed at `view`, drawing with `tool`, with `shapes` on its frame. */
function layer(view: View = { x: 0, y: 0, scale: 1 }, tool: Tool = 'select', shapes: Place[] = []) {
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockReturnValue({
    ...BOUNDS,
    x: BOUNDS.left,
    y: BOUNDS.top,
    right: BOUNDS.left + BOUNDS.width,
    bottom: BOUNDS.top + BOUNDS.height,
    toJSON: () => undefined,
  })
  const scope = effectScope()
  const drawing = scope.run(() =>
    useDrawing({ of: () => ({ dataset: 'liver', frame: 0 }), name: (kind, n) => `${kind} ${n}` }),
  )!
  shapes.forEach((place) => drawing.add(place))
  drawing.choose(undefined)
  drawing.use(tool)
  const zoomAt = vi.fn()
  const wrapper = mount(ShapesLayer, {
    props: { drawing, view, size: SIZE, zoomAt },
    attachTo: document.body,
  })
  /** A pointer event at the box's `at` on `target`, the layer's if none. */
  const pointer = (type: string, at: Point, target?: Element, more: PointerEventInit = {}) => {
    const event = new PointerEvent(type, {
      clientX: BOUNDS.left + at[0],
      clientY: BOUNDS.top + at[1],
      button: 0,
      pointerId: 3,
      bubbles: true,
      cancelable: true,
      ...more,
    })
    ;(target ?? wrapper.element).dispatchEvent(event)
    return event
  }
  /** Whether the layer took key `name`. */
  const key = (name: string, more: KeyboardEventInit = {}) => {
    const event = new KeyboardEvent('keydown', { key: name, cancelable: true, ...more })
    ;(wrapper.vm as unknown as { key: (event: KeyboardEvent) => void }).key(event)
    return event.defaultPrevented
  }
  return { drawing, wrapper, zoomAt, pointer, key }
}

/** The frame's point `at` on the page, at `view`. */
const page = (view: View, [x, y]: Point): Point => [
  view.x + x * view.scale,
  view.y + y * view.scale,
]

describe('the shapes drawn', () => {
  it('are where they are at the picture’s zoom, labelled', () => {
    const view = { x: 10, y: 20, scale: 2 }
    const line: Place = {
      shape: 'line',
      points: [
        [0, 0],
        [5, 5],
      ],
    }
    const { wrapper } = layer(view, 'select', [BOX, { shape: 'point', x: 3, y: 4 }, line])
    const [box, point, drawn] = wrapper.findAll('[data-shape]')
    expect(box!.attributes('data-kind')).toBe('box')
    expect(box!.get('polygon.line').attributes('points')).toBe('30,60 90,60 90,140 30,140')
    expect(box!.get('text').text()).toBe('box 1')
    expect(box!.get('text').attributes()).toMatchObject({ x: '30', y: String(60 - 8) })
    expect(point!.get('circle.line').attributes()).toMatchObject({ cx: '16', cy: '28' })
    expect(drawn!.get('polyline.line').attributes('points')).toBe('10,20 20,30')
  })

  it('follow the picture as it moves', async () => {
    const { wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'select', [BOX])
    await wrapper.setProps({ view: { x: -10, y: 0, scale: 0.5 } })
    expect(wrapper.get('polygon.line').attributes('points')).toBe('-5,10 10,10 10,30 -5,30')
  })

  it('show the chosen one’s handles while choosing, and none while drawing', async () => {
    const { wrapper, drawing } = layer({ x: 0, y: 0, scale: 1 }, 'select', [BOX])
    expect(wrapper.findAll('.handle')).toHaveLength(0)
    drawing.choose(0)
    await nextTick()
    expect(wrapper.findAll('.handle').map((one) => one.attributes('x'))).toEqual([
      '5',
      '35',
      '35',
      '5',
    ])
    expect(wrapper.get('[data-shape="0"]').classes()).toContain('chosen')
    drawing.use('box')
    await nextTick()
    expect(wrapper.findAll('.handle')).toHaveLength(0)
  })

  it('show the crosshair only while drawing', async () => {
    const { wrapper, drawing } = layer()
    expect(wrapper.find('.cross').exists()).toBe(false)
    expect(wrapper.classes()).not.toContain('drawing')
    drawing.use('line')
    await nextTick()
    expect(wrapper.find('.cross').exists()).toBe(true)
    expect(wrapper.classes()).toContain('drawing')
    expect(wrapper.attributes('data-tool')).toBe('line')
  })
})

describe('drawing by the pointer', () => {
  it.each([0.5, 1, 4])('drags a box in the frame’s pixels at a zoom of %s', async (scale) => {
    const view = { x: 7, y: -3, scale }
    const { drawing, pointer, wrapper } = layer(view, 'box')
    pointer('pointerdown', page(view, [10, 20]))
    pointer('pointermove', page(view, [25, 30]))
    await nextTick()
    // Dashed to the pointer as it goes.
    expect(wrapper.get('.draft polygon.line').attributes('points')).toBe(
      (
        [
          [10, 20],
          [25, 20],
          [25, 30],
          [10, 30],
        ] as Point[]
      )
        .map((point) => page(view, point).join(','))
        .join(' '),
    )
    expect(drawing.preview.value).toEqual({ shape: 'box', x: 10, y: 20, width: 15, height: 10 })
    pointer('pointerup', page(view, [40, 60]))
    expect(drawing.shapes.value[0]!.at).toEqual(BOX)
  })

  it('makes a point of a press, the pointer captured', () => {
    const capture = vi.spyOn(Element.prototype, 'setPointerCapture').mockReturnValue(undefined)
    const view = { x: 0, y: 0, scale: 2 }
    const { drawing, pointer } = layer(view, 'point')
    pointer('pointerdown', [30, 40])
    expect(capture).toHaveBeenCalledWith(3)
    expect(drawing.shapes.value[0]!.at).toEqual({ shape: 'point', x: 15, y: 20 })
  })

  it('makes a line of two presses', async () => {
    const view = { x: 0, y: 0, scale: 4 }
    const { drawing, pointer, wrapper } = layer(view, 'line')
    pointer('pointerdown', [4, 4])
    // A release less than a drag from its press.
    pointer('pointerup', [7, 4])
    expect(drawing.draft.value).toEqual([[1, 1]])
    await nextTick()
    // Only a polygon's first point is marked, as a press there ends it.
    expect(wrapper.find('.draft polyline.line').exists()).toBe(true)
    expect(wrapper.find('.draft .first').exists()).toBe(false)
    pointer('pointerdown', [40, 4])
    pointer('pointerup', [40, 4])
    expect(drawing.shapes.value[0]!.at).toEqual({
      shape: 'line',
      points: [
        [1, 1],
        [10, 1],
      ],
    })
  })

  it('makes a drag of a release farther than four CSS pixels from its press', () => {
    const view = { x: 0, y: 0, scale: 4 }
    const { drawing, pointer } = layer(view, 'line')
    pointer('pointerdown', [4, 4])
    pointer('pointerup', [8.5, 4])
    expect(drawing.shapes.value).toHaveLength(1)
  })

  it('makes a polygon of presses, ended by a double click', async () => {
    const view = { x: 0, y: 0, scale: 1 }
    const { drawing, pointer, wrapper } = layer(view, 'polygon')
    for (const at of [
      [0, 0],
      [40, 0],
      [0, 30],
    ] as Point[]) {
      pointer('pointerdown', at)
      pointer('pointerup', at)
    }
    // The double click's second press adds nothing.
    pointer('pointerdown', [0, 31])
    pointer('pointerup', [0, 31])
    await nextTick()
    expect(wrapper.find('.draft .first').attributes()).toMatchObject({ cx: '0', cy: '0' })
    wrapper.element.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))
    expect(drawing.shapes.value[0]!.at).toEqual({
      shape: 'polygon',
      points: [
        [0, 0],
        [40, 0],
        [0, 30],
      ],
    })
  })

  it.each([0.5, 4])(
    'closes a polygon by a press within eight CSS pixels of its first at a zoom of %s',
    (scale) => {
      const view = { x: 0, y: 0, scale }
      const { drawing, pointer } = layer(view, 'polygon')
      for (const at of [
        [10, 10],
        [90, 10],
        [10, 60],
        [16, 15],
      ] as Point[])
        pointer('pointerdown', at)
      expect(drawing.shapes.value[0]!.at).toMatchObject({ shape: 'polygon' })
      expect(drawing.shapes.value[0]!.at).toHaveProperty('points.length', 3)
    },
  )

  it('keeps a press within the frame', () => {
    const { drawing, pointer } = layer({ x: 0, y: 0, scale: 1 }, 'point')
    pointer('pointerdown', [-20, 500])
    expect(drawing.shapes.value[0]!.at).toEqual({ shape: 'point', x: 0, y: 300 })
  })

  it('adds nothing for a release without a press on the layer', () => {
    const { drawing, pointer } = layer({ x: 0, y: 0, scale: 1 }, 'line')
    pointer('pointerdown', [10, 10])
    pointer('pointerup', [10, 10])
    // A press elsewhere, let go of over the layer.
    pointer('pointerup', [90, 50])
    expect(drawing.draft.value).toEqual([[10, 10]])
    expect(drawing.shapes.value).toEqual([])
  })

  it('draws nothing by any button but the first', () => {
    const { drawing, pointer } = layer({ x: 0, y: 0, scale: 1 }, 'point')
    pointer('pointerdown', [5, 5], undefined, { button: 2 })
    expect(drawing.shapes.value).toEqual([])
  })

  it('draws on a shape rather than choosing it', async () => {
    const { drawing, pointer, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'point', [BOX])
    // Vue's listeners let by an event stamped no later than they were added, as one that was
    // dispatched before them; this one goes through two, so the clock moves on from the mount.
    const mounted = Date.now()
    await vi.waitFor(() => expect(Date.now()).toBeGreaterThan(mounted))
    const shape = wrapper.get('[data-shape="0"] polygon.line').element
    pointer('pointerdown', [20, 30], shape)
    expect(drawing.shapes.value).toHaveLength(2)
    expect(drawing.chosen.value).toBe(1)
    // Nor is it dragged.
    pointer('pointermove', [60, 70], shape)
    pointer('pointerup', [60, 70], shape)
    expect(drawing.shapes.value[0]!.at).toEqual(BOX)
  })

  it('zooms by the wheel about the pointer, only while drawing', async () => {
    const { zoomAt, drawing, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'box')
    /** A turn of the wheel at `at`: happy-dom's leaves out where. */
    const wheel = (deltaY: number, [x, y]: Point) => {
      const event = new WheelEvent('wheel', { deltaY, cancelable: true, bubbles: true })
      Object.defineProperties(event, {
        clientX: { value: BOUNDS.left + x },
        clientY: { value: BOUNDS.top + y },
      })
      wrapper.element.dispatchEvent(event)
      return event.defaultPrevented
    }
    expect(wheel(-100, [30, 40])).toBe(true)
    expect(zoomAt).toHaveBeenLastCalledWith(1.2, 30, 40)
    wheel(100, [1, 2])
    expect(zoomAt).toHaveBeenLastCalledWith(1 / 1.2, 1, 2)
    drawing.use('select')
    await nextTick()
    expect(wheel(-100, [30, 40])).toBe(false)
    expect(zoomAt).toHaveBeenCalledTimes(2)
  })
})

describe('drawing by the keys', () => {
  it.each([0.5, 2])('adds a point at the crosshair, the box’s middle, at a zoom of %s', (scale) => {
    const view = { x: 20, y: -10, scale }
    const { drawing, key } = layer(view, 'point')
    expect(key(' ')).toBe(true)
    expect(drawing.shapes.value[0]!.at).toEqual({
      shape: 'point',
      x: (100 - 20) / scale,
      y: (50 + 10) / scale,
    })
  })

  it('makes a polygon of points at the crosshair as the picture moves, ended by Enter', async () => {
    const { drawing, key, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'polygon')
    key(' ')
    // The arrows are the picture's: it moves, and the crosshair is over another point.
    expect(key('ArrowRight')).toBe(false)
    await wrapper.setProps({ view: { x: -80, y: 0, scale: 1 } })
    expect(drawing.cursor.value).toEqual([180, 50])
    expect(drawing.preview.value).toBeUndefined()
    key(' ')
    await wrapper.setProps({ view: { x: -80, y: -60, scale: 1 } })
    key(' ')
    expect(drawing.draft.value).toEqual([
      [100, 50],
      [180, 50],
      [180, 110],
    ])
    expect(key('Enter')).toBe(true)
    expect(drawing.shapes.value[0]!.at).toHaveProperty('shape', 'polygon')
  })

  it('makes a box of two points at the crosshair', async () => {
    const { drawing, key, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'box')
    key(' ')
    await wrapper.setProps({ view: { x: -30, y: -20, scale: 1 } })
    expect(drawing.preview.value).toEqual({ shape: 'box', x: 100, y: 50, width: 30, height: 20 })
    key(' ')
    expect(drawing.shapes.value[0]!.at).toEqual({
      shape: 'box',
      x: 100,
      y: 50,
      width: 30,
      height: 20,
    })
  })

  it('stops following the crosshair once the pointer presses', async () => {
    const { drawing, key, pointer, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'polygon')
    key(' ')
    pointer('pointerdown', [10, 10])
    await wrapper.setProps({ view: { x: -30, y: 0, scale: 1 } })
    expect(drawing.cursor.value).toEqual([10, 10])
  })

  it('aims at the crosshair as a key is pressed, not where the pointer was', () => {
    const { drawing, key, pointer } = layer({ x: 0, y: 0, scale: 1 }, 'box')
    pointer('pointermove', [10, 10])
    expect(drawing.cursor.value).toEqual([10, 10])
    key(' ')
    expect(drawing.cursor.value).toEqual([100, 50])
    // No box from the crosshair to the pointer's old place.
    expect(drawing.preview.value).toBeUndefined()
  })

  it('stops following the crosshair once the pointer moves', async () => {
    const { drawing, key, pointer, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'line')
    key(' ')
    pointer('pointermove', [10, 10])
    await wrapper.setProps({ view: { x: -30, y: 0, scale: 1 } })
    expect(drawing.cursor.value).toEqual([10, 10])
  })

  it('lets go of the shape begun by Escape, and takes Escape only then', () => {
    const { drawing, key } = layer({ x: 0, y: 0, scale: 1 }, 'line')
    expect(key('Escape')).toBe(false)
    key(' ')
    expect(key('Escape')).toBe(true)
    expect(drawing.draft.value).toEqual([])
  })

  it('leaves the picture’s own keys to it', () => {
    const { key } = layer({ x: 0, y: 0, scale: 1 }, 'polygon')
    for (const name of ['+', '-', '0', 'ArrowLeft', 'ArrowUp', 'PageDown', 'a'])
      expect(key(name)).toBe(false)
  })

  it('removes the shape chosen by Delete', () => {
    const { drawing, key } = layer({ x: 0, y: 0, scale: 1 }, 'box', [BOX])
    expect(key('Delete')).toBe(false)
    drawing.choose(0)
    expect(key('Delete')).toBe(true)
    expect(drawing.shapes.value).toEqual([])
  })
})

describe('choosing', () => {
  it.each([0.5, 1, 4])('moves a shape by a drag in the frame’s pixels at a zoom of %s', (scale) => {
    const capture = vi.spyOn(Element.prototype, 'setPointerCapture').mockReturnValue(undefined)
    const view = { x: 3, y: 5, scale }
    const { drawing, pointer, wrapper } = layer(view, 'select', [BOX])
    const shape = wrapper.get('[data-shape="0"] polygon.line').element
    pointer('pointerdown', page(view, [20, 30]), shape)
    expect(drawing.chosen.value).toBe(0)
    expect(capture).toHaveBeenCalledWith(3)
    pointer('pointermove', page(view, [25, 28]), shape)
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, x: 15, y: 18 })
    // From where the drag began.
    pointer('pointermove', page(view, [21, 30]), shape)
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, x: 11, y: 20 })
    pointer('pointerup', page(view, [21, 30]), shape)
    pointer('pointermove', page(view, [50, 50]))
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, x: 11, y: 20 })
  })

  it('keeps a shape dragged within its frame', () => {
    const view = { x: 0, y: 0, scale: 1 }
    const { drawing, pointer, wrapper } = layer(view, 'select', [BOX])
    const shape = wrapper.get('[data-shape="0"] polygon.line').element
    pointer('pointerdown', [20, 30], shape)
    pointer('pointermove', [-100, 900], shape)
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, x: 0, y: 260 })
  })

  it('moves a vertex by its handle, within the frame', async () => {
    const view = { x: 0, y: 0, scale: 2 }
    const { drawing, pointer, wrapper } = layer(view, 'select', [BOX])
    drawing.choose(0)
    await nextTick()
    const handle = wrapper.get('.handle[data-vertex="2"]').element
    pointer('pointerdown', page(view, [40, 60]), handle)
    pointer('pointermove', page(view, [50, 65]), handle)
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, width: 40, height: 45 })
    pointer('pointermove', page(view, [900, 65]), handle)
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, width: 390, height: 45 })
  })

  it('chooses nothing by any button but the first', () => {
    const { drawing, pointer, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'select', [BOX])
    pointer('pointerdown', [20, 30], wrapper.get('[data-shape="0"] polygon.line').element, {
      button: 1,
    })
    expect(drawing.chosen.value).toBeUndefined()
  })

  it.each([0.5, 1, 4])('nudges the shape chosen a frame’s pixel at a zoom of %s', async (scale) => {
    const { drawing, key } = layer({ x: 0, y: 0, scale }, 'select', [BOX])
    expect(key('ArrowRight')).toBe(false)
    drawing.choose(0)
    expect(key('ArrowRight')).toBe(true)
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, x: 11 })
    key('ArrowDown')
    key('ArrowLeft')
    key('ArrowLeft')
    key('ArrowUp', { shiftKey: true })
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, x: 9, y: 11 })
    key('ArrowDown', { shiftKey: true })
    key('ArrowRight', { shiftKey: true })
    expect(drawing.shapes.value[0]!.at).toEqual({ ...BOX, x: 19, y: 21 })
  })

  it('ends a drag’s change as it is let go, a shape’s or a handle’s', async () => {
    const view = { x: 0, y: 0, scale: 1 }
    const { drawing, pointer, wrapper } = layer(view, 'select', [BOX])
    const kept = () => drawing.shown.value!.kept
    const before = kept()
    const shape = wrapper.get('[data-shape="0"] polygon.line').element
    pointer('pointerdown', [20, 30], shape)
    pointer('pointermove', [25, 30], shape)
    expect(kept()).toBe(before)
    pointer('pointerup', [25, 30], shape)
    expect(kept().shapes[0]!.at).toEqual({ ...BOX, x: 15 })
    await nextTick()
    const handle = wrapper.get('.handle[data-vertex="2"]').element
    pointer('pointerdown', [45, 60], handle)
    pointer('pointermove', [55, 60], handle)
    expect(kept().shapes[0]!.at).toEqual({ ...BOX, x: 15 })
    pointer('pointerup', [55, 60], handle)
    expect(kept().shapes[0]!.at).toEqual({ ...BOX, x: 15, width: 40 })
  })

  it('ends nudges’ change once the keys rest half a second', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      const { drawing, key } = layer({ x: 0, y: 0, scale: 1 }, 'select', [BOX])
      const kept = () => drawing.shown.value!.kept.shapes[0]!.at
      drawing.choose(0)
      key('ArrowRight')
      vi.advanceTimersByTime(499)
      key('ArrowRight')
      vi.advanceTimersByTime(499)
      expect(kept()).toEqual(BOX)
      vi.advanceTimersByTime(1)
      expect(kept()).toEqual({ ...BOX, x: 12 })
    } finally {
      vi.useRealTimers()
    }
  })

  it('ends nudges’ change as it goes, before the keys rest', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    try {
      const { drawing, key, wrapper } = layer({ x: 0, y: 0, scale: 1 }, 'select', [BOX])
      drawing.choose(0)
      key('ArrowDown')
      wrapper.unmount()
      expect(drawing.shown.value!.kept.shapes[0]!.at).toEqual({ ...BOX, y: 21 })
      expect(vi.getTimerCount()).toBe(0)
    } finally {
      vi.useRealTimers()
    }
  })

  it('removes the shape chosen by Delete or Backspace, and chooses none by Escape', () => {
    const { drawing, key } = layer({ x: 0, y: 0, scale: 1 }, 'select', [BOX, BOX, BOX])
    expect(key('Escape')).toBe(false)
    drawing.choose(0)
    expect(key('Backspace')).toBe(true)
    drawing.choose(0)
    expect(key('Delete')).toBe(true)
    expect(drawing.shapes.value).toHaveLength(1)
    drawing.choose(0)
    expect(key('Escape')).toBe(true)
    expect(drawing.chosen.value).toBeUndefined()
    expect(key(' ')).toBe(false)
    expect(drawing.shapes.value).toHaveLength(1)
  })
})
