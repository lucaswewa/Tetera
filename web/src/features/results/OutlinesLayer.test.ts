// The outlines over a frame (P4.10b): drawn once a frame as the view moves; drawn whole once while
// the frame fits, then only moved, drawn larger or smaller as the view zooms until the zoom
// settles; only those in the view when it doesn't; the one chosen over them; the counts in the view
// and in the frame. A canvas's context, the layout, the frames and the time are faked: happy-dom
// has none of them.
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { readOutlines } from './outlines'
import OutlinesLayer from './OutlinesLayer.vue'
import type { Read } from './useOutlines'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        outlines: {
          density: '{name}: {view}; {frame}',
          view: '{count} in view',
          viewMm2: '{count} in view, {density} per mm²',
          frame: '{count} in the frame',
          frameMm2: '{count} in the frame, {density} per mm²',
          unread: "The outlines can't be read: {why}",
        },
      },
    },
  })

/** A set of boxes, each `[x, y]`, 10 pixels a side, in a frame `width` × `height`. */
const read = (artifact: string, boxes: [number, number][], width = 1_000, height = 500): Read => ({
  artifact,
  name: `found ${artifact}`,
  outlines: readOutlines({
    width,
    height,
    shapes: boxes.map(([x, y], k) => ({
      at: { shape: 'box', x, y, width: 10, height: 10 },
      label: String(k + 1),
    })),
  }),
})
const NUCLEI = read('nuclei', [
  [10, 10],
  [100, 50],
  [600, 300],
])

/** Each canvas made, and what was asked of its context. */
let canvases: { canvas: HTMLCanvasElement; calls: unknown[][] }[] = []
let frames: FrameRequestCallback[] = []
let resized: ResizeObserverCallback | undefined
let disconnected = false
let cancelled: number[] = []
let now = 0

beforeEach(() => {
  canvases = []
  frames = []
  disconnected = false
  cancelled = []
  now = 0
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  vi.spyOn(performance, 'now').mockImplementation(() => now)
  vi.stubGlobal('devicePixelRatio', 1)
  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => frames.push(run))
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    cancelled.push(id)
    frames[id - 1] = () => undefined
  })
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(callback: ResizeObserverCallback) {
        resized = callback
      }
      observe() {}
      disconnect() {
        disconnected = true
      }
    },
  )
  // happy-dom lays nothing out: the canvas 200 × 100 CSS pixels as it mounts.
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(
    new DOMRect(0, 0, 200, 100),
  )
  vi.spyOn(window, 'getComputedStyle').mockReturnValue({
    getPropertyValue: (name: string) =>
      ({ '--overlay-line': 'white', '--overlay-halo': 'black', '--accent-fill': 'pink' })[name] ??
      '',
    fontSize: '12px',
    fontFamily: 'sans',
  } as unknown as CSSStyleDeclaration)
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (
    this: HTMLCanvasElement,
  ) {
    let held = canvases.find(({ canvas }) => canvas === this)
    if (held === undefined) {
      held = { canvas: this, calls: [] }
      canvases.push(held)
    }
    const { calls } = held
    return new Proxy(
      {},
      {
        get:
          (_, name: string) =>
          (...args: unknown[]) =>
            calls.push([name, ...args]),
        set: (_, name: string, value: unknown) => (calls.push([name, value]), true),
      },
    ) as unknown as CanvasRenderingContext2D
  } as unknown as typeof HTMLCanvasElement.prototype.getContext)
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

/** Runs the frames asked for, as the browser would at its next, and lets the page follow. */
async function frame() {
  const now = frames
  frames = []
  now.forEach((run) => run(0))
  await flushPromises()
}

async function layer(props: Record<string, unknown> = {}) {
  const wrapper = mount(OutlinesLayer, {
    props: { shown: [NUCLEI], view: { x: 0, y: 0, scale: 1 }, pixel: 2, ...props },
    global: { plugins: [strings()] },
  })
  await frame()
  const mine = wrapper.get('canvas').element
  const page = () => canvases.find(({ canvas }) => canvas === mine)!
  const wholes = () => canvases.filter(({ canvas }) => !canvas.classList.contains('outlines'))
  const named = (calls: unknown[][], name: string) => calls.filter(([one]) => one === name)
  return { wrapper, page, wholes, named }
}

describe('the outlines over a frame', () => {
  it('are drawn as it mounts, the count of those in the view kept', async () => {
    const { wrapper, page } = await layer()
    const canvas = wrapper.get('canvas')
    expect(canvas.attributes('data-drawn')).toBe('2')
    expect(canvas.attributes('data-sets')).toBe('1')
    expect(canvas.attributes('aria-hidden')).toBe('true')
    expect(canvas.attributes('data-view')).toBe('0 0 1')
    expect(canvas.attributes('data-chosen')).toBeUndefined()
    expect([canvas.element.width, canvas.element.height]).toEqual([200, 100])
    expect(page().calls[0]).toEqual(['setTransform', 1, 0, 0, 1, 0, 0])
  })

  it('are drawn whole once while the frame fits, and only moved as the view pans', async () => {
    const { wrapper, page, wholes, named } = await layer()
    expect(wholes()).toHaveLength(1)
    const [whole] = wholes()
    // The frame, 1,000 × 500 at 1, and 24 CSS pixels round it.
    expect([whole!.canvas.width, whole!.canvas.height]).toEqual([1_048, 548])
    expect(named(whole!.calls, 'moveTo')).toEqual([
      ['moveTo', 34, 34],
      ['moveTo', 124, 74],
      ['moveTo', 624, 324],
    ])
    expect(named(page().calls, 'drawImage')).toEqual([
      ['drawImage', whole!.canvas, -24, -24, 1_048, 548],
    ])
    await wrapper.setProps({ view: { x: -500, y: -250, scale: 1 } })
    await frame()
    expect(wholes()).toHaveLength(1)
    expect(named(page().calls, 'drawImage').at(-1)).toEqual([
      'drawImage',
      whole!.canvas,
      -524,
      -274,
      1_048,
      548,
    ])
    expect(wrapper.get('canvas').attributes('data-drawn')).toBe('1')
  })

  it('are drawn whole again when they change, or the look does', async () => {
    const { wrapper, wholes } = await layer()
    await wrapper.setProps({ shown: [read('nuclei', [[1, 1]])] })
    await frame()
    expect(wholes()).toHaveLength(2)
    await wrapper.setProps({ look: 'dark magenta' })
    await frame()
    expect(wholes()).toHaveLength(2)
    vi.mocked(getComputedStyle).mockReturnValue({
      getPropertyValue: (name: string) => (name === '--overlay-line' ? 'grey' : ''),
      fontSize: '12px',
      fontFamily: 'sans',
    } as unknown as CSSStyleDeclaration)
    await wrapper.setProps({ look: 'light magenta' })
    await frame()
    expect(wholes()).toHaveLength(3)
    expect(wholes()[2]!.calls).toContainEqual(['strokeStyle', 'grey'])
  })

  it('are drawn larger or smaller as the view zooms, and whole again once it settles', async () => {
    const { wrapper, page, wholes, named } = await layer()
    const [first] = wholes()
    now = 1_000
    await wrapper.setProps({ view: { x: 0, y: 0, scale: 0.5 } })
    await frame()
    expect(wholes()).toHaveLength(1)
    expect(named(page().calls, 'drawImage').at(-1)).toEqual([
      'drawImage',
      first!.canvas,
      -12,
      -12,
      524,
      274,
    ])
    now = 1_100
    await wrapper.setProps({ view: { x: 10, y: 0, scale: 0.5 } })
    await frame()
    expect(wholes()).toHaveLength(1)
    // One wait for the zoom to settle at a time, however often it is drawn while zooming.
    expect(vi.getTimerCount()).toBe(1)
    now = 1_149
    vi.advanceTimersByTime(149)
    await frame()
    expect(wholes()).toHaveLength(1)
    now = 1_150
    vi.advanceTimersByTime(1)
    await frame()
    expect(wholes()).toHaveLength(2)
    const [, second] = wholes()
    expect([second!.canvas.width, second!.canvas.height]).toEqual([548, 298])
    expect(named(page().calls, 'drawImage').at(-1)).toEqual([
      'drawImage',
      second!.canvas,
      -14,
      -24,
      548,
      298,
    ])
  })

  it('are drawn whole on the screen’s own pixels, and again as they change', async () => {
    vi.stubGlobal('devicePixelRatio', 2)
    const { wrapper, page, wholes, named } = await layer()
    const [whole] = wholes()
    expect([whole!.canvas.width, whole!.canvas.height]).toEqual([2_096, 1_096])
    expect(whole!.calls[0]).toEqual(['setTransform', 2, 0, 0, 2, 0, 0])
    expect(named(page().calls, 'drawImage')).toEqual([
      ['drawImage', whole!.canvas, -24, -24, 1_048, 548],
    ])
    // Moved to a screen of other pixels.
    vi.stubGlobal('devicePixelRatio', 1)
    await wrapper.setProps({ view: { x: 1, y: 0, scale: 1 } })
    await frame()
    expect(wholes()).toHaveLength(2)
  })

  it('are none drawn once none are shown', async () => {
    const { wrapper, page, named } = await layer()
    await wrapper.setProps({ shown: [] })
    await frame()
    expect(wrapper.get('canvas').attributes('data-drawn')).toBe('0')
    expect(named(page().calls, 'moveTo')).toEqual([])
  })

  it('are drawn whole at once when nothing was drawn whole before', async () => {
    const { wrapper, wholes } = await layer({ shown: [] })
    expect(wholes()).toHaveLength(0)
    expect(wrapper.get('canvas').attributes('data-drawn')).toBe('0')
    now = 1_000
    await wrapper.setProps({ shown: [NUCLEI], view: { x: 0, y: 0, scale: 0.5 } })
    await frame()
    expect(wholes()).toHaveLength(1)
  })

  it('are drawn only in the view where the frame drawn whole would be too large', async () => {
    // 4,000 × 2,500 pixels and their margin, at 1, are over 8 Mi of the screen's.
    const large = read(
      'large',
      [
        [10, 10],
        [2_500, 10],
      ],
      4_000,
      2_500,
    )
    const { page, wholes, named } = await layer({ shown: [large] })
    expect(wholes()).toHaveLength(0)
    expect(named(page().calls, 'drawImage')).toEqual([])
    expect(named(page().calls, 'moveTo')).toEqual([['moveTo', 10, 10]])
  })

  it('count the screen’s own pixels in what is drawn whole', async () => {
    vi.stubGlobal('devicePixelRatio', 3)
    // 1,000 × 1,000 and their margin, at 3 to a CSS pixel: over 8 Mi.
    const square = read('square', [[10, 10]], 1_000, 1_000)
    const { page, wholes } = await layer({ shown: [square] })
    expect(wholes()).toHaveLength(0)
    expect(page().calls[0]).toEqual(['setTransform', 3, 0, 0, 3, 0, 0])
    expect(page().canvas.width).toBe(600)
  })

  it('show the one chosen over those drawn whole, without drawing them again', async () => {
    const { wrapper, page, wholes } = await layer()
    await wrapper.setProps({ chosen: { artifact: 'nuclei', index: 1 } })
    await frame()
    expect(wholes()).toHaveLength(1)
    expect(wrapper.get('canvas').attributes('data-chosen')).toBe('nuclei/1')
    const after = page().calls.slice(page().calls.findLastIndex(([name]) => name === 'drawImage'))
    expect(after).toContainEqual(['moveTo', 100, 50])
    expect(after).toContainEqual(['strokeStyle', 'pink'])
    // Over the whole, not in its place (P4.10b′'s manual run).
    expect(after.map(([name]) => name)).not.toContain('clearRect')
    await wrapper.setProps({ chosen: { artifact: 'other', index: 1 } })
    await frame()
    const none = page().calls.slice(page().calls.findLastIndex(([name]) => name === 'drawImage'))
    expect(none).not.toContainEqual(['strokeStyle', 'pink'])
  })

  it('show the one chosen where only those in the view are drawn', async () => {
    const large = read(
      'large',
      [
        [10, 10],
        [50, 10],
      ],
      4_000,
      2_500,
    )
    const { page } = await layer({ shown: [large], chosen: { artifact: 'large', index: 1 } })
    expect(page().calls).toContainEqual(['strokeStyle', 'pink'])
    const { page: other } = await layer({ shown: [large], chosen: { artifact: 'else', index: 1 } })
    expect(other().calls).not.toContainEqual(['strokeStyle', 'pink'])
  })

  it('are drawn once a frame, however often the view moves before it', async () => {
    const { wrapper, page, named } = await layer()
    await wrapper.setProps({ view: { x: 1, y: 0, scale: 1 } })
    await wrapper.setProps({ view: { x: 2, y: 0, scale: 1 } })
    expect(frames).toHaveLength(1)
    await frame()
    expect(named(page().calls, 'drawImage')).toHaveLength(2)
  })

  it('are drawn again as the canvas changes its size', async () => {
    const { page } = await layer()
    resized!([{ contentRect: { width: 50, height: 40 } } as ResizeObserverEntry], {} as never)
    await flushPromises()
    await frame()
    expect([page().canvas.width, page().canvas.height]).toEqual([50, 40])
    resized!([], {} as never)
    await flushPromises()
    expect(frames).toHaveLength(0)
  })

  it('draw nothing more once the page goes', async () => {
    const { wrapper, wholes } = await layer()
    now = 1_000
    await wrapper.setProps({ view: { x: 0, y: 0, scale: 0.5 } })
    await frame()
    await wrapper.setProps({ view: { x: 3, y: 0, scale: 0.5 } })
    expect(frames).toHaveLength(1)
    wrapper.unmount()
    expect(cancelled).toEqual([1])
    expect(vi.getTimerCount()).toBe(0)
    expect(disconnected).toBe(true)
    await frame()
    vi.advanceTimersByTime(1_000)
    await frame()
    expect(wholes()).toHaveLength(1)
  })
})

describe('the counts', () => {
  it('are of those in the view and in the frame, and to a mm²', async () => {
    const { wrapper } = await layer()
    // 200 × 100 pixels of 2 µm in view: 0.08 mm²; 1,000 × 500 in the frame: 2 mm².
    expect(wrapper.get('[data-density="nuclei"]').text()).toBe(
      'found nuclei: 2 in view, 25 per mm²; 3 in the frame, 2 per mm²',
    )
  })

  it('are counts alone where a pixel’s size isn’t known', async () => {
    const { wrapper } = await layer({ pixel: undefined })
    expect(wrapper.get('[data-density]').text()).toBe('found nuclei: 2 in view; 3 in the frame')
  })

  it('follow the view', async () => {
    const { wrapper } = await layer()
    await wrapper.setProps({ view: { x: -500, y: -250, scale: 1 } })
    expect(wrapper.get('[data-density]').text()).toContain('1 in view')
  })

  it('are of each set of outlines', async () => {
    const { wrapper } = await layer({ shown: [NUCLEI, read('cells', [[0, 0]])] })
    expect(wrapper.findAll('[data-density]').map((one) => one.attributes('data-density'))).toEqual([
      'nuclei',
      'cells',
    ])
  })

  it('aren’t shown without outlines, nor is why they couldn’t be read until they couldn’t', async () => {
    const { wrapper } = await layer({ shown: [] })
    expect(wrapper.find('.counts').exists()).toBe(false)
    const { wrapper: failed } = await layer({ shown: [], unread: 'no such file' })
    expect(failed.get('[role="alert"]').text()).toBe("The outlines can't be read: no such file")
  })
})
