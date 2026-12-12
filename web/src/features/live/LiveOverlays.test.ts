// The overlays' layer (P4.05b′): the crosshair through the frame's centre and the ROI with its
// corners, placed through the view's transform; the ROI moved by a drag on it or the arrows, and
// stretched by a corner the same ways, in the frame's pixels, without panning the view. And those
// that read the statistics (P4.05b″): the saturated cells, and the profiles through their point,
// which the arrows move.
import { mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import LiveOverlays, { type Profiles } from './LiveOverlays.vue'
import type { LiveStatistics } from './readings'
import { fitted, toDevice, zoomed, type Box, type View } from './view'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        live: {
          roiMove: 'roi {width}×{height} at {x},{y}',
          roiKeys: 'keys',
          point: 'point {x},{y}',
          pointKeys: 'point keys',
          corner: {
            'top-left': 'tl',
            'top-right': 'tr',
            'bottom-left': 'bl',
            'bottom-right': 'br',
          },
        },
      },
    },
  })

const FRAME = { width: 912, height: 608 }
/** The whole frame on a canvas of 456 × 304 device pixels: half a device pixel a frame pixel. */
const HALF = fitted(FRAME, { width: 456, height: 304 })
const ROI: Box = { x: 100, y: 50, width: 40, height: 30 }

beforeEach(() => {
  // The layer's box: 228 × 152 CSS pixels at (0, 0), two device pixels to one, so a CSS pixel
  // is four of the frame's.
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(
    new DOMRect(0, 0, 228, 152),
  )
})

afterEach(() => {
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

function layer(
  props: {
    view?: View
    crosshair?: boolean
    roi?: Box
    saturated?: readonly Box[]
    profiles?: Profiles
  } = {},
) {
  return mount(LiveOverlays, {
    props: { view: HALF, crosshair: false, roi: undefined, ...props },
    global: { plugins: [strings()] },
    attachTo: document.body,
  })
}

/** A share of the canvas, as its CSS says it. */
const share = (value: string | undefined) => Number.parseFloat(value ?? 'NaN')

describe('the overlays', () => {
  it('draw the crosshair through the frame’s centre, across the frame, in device pixels', () => {
    // Twice as close about the canvas's top-left corner: the frame's centre at its far corner.
    const view = zoomed(HALF, 2, { x: 0, y: 0 })
    const wrapper = layer({ view, crosshair: true })
    const svg = wrapper.get('svg[data-overlay="crosshair"]')
    expect(svg.attributes('viewBox')).toBe('0 0 456 304')
    expect(svg.attributes('aria-hidden')).toBe('true')
    const lines = svg
      .findAll('line.line')
      .map((line) => ['x1', 'y1', 'x2', 'y2'].map((at) => Number(line.attributes(at))))
    expect(lines).toEqual([
      [0, 304, 912, 304],
      [456, 0, 456, 608],
    ])
    // Each on a halo of its own.
    expect(svg.findAll('line.halo')).toHaveLength(2)
    expect(layer({ crosshair: false }).find('svg').exists()).toBe(false)
  })

  it('place the ROI and its corners in hundredths of the canvas, named for a reader', () => {
    const wrapper = layer({ roi: ROI })
    const box = wrapper.get<HTMLButtonElement>('button[data-overlay="roi"]').element.style
    // From (50, 25) to (70, 40) device pixels, on 456 × 304.
    expect(share(box.left)).toBeCloseTo((50 / 456) * 100, 9)
    expect(share(box.top)).toBeCloseTo((25 / 304) * 100, 9)
    expect(share(box.width)).toBeCloseTo((20 / 456) * 100, 9)
    expect(share(box.height)).toBeCloseTo((15 / 304) * 100, 9)
    const corners = wrapper.findAll<HTMLButtonElement>('button.corner')
    expect(corners.map((c) => [c.attributes('data-corner'), c.attributes('aria-label')])).toEqual([
      ['top-left', 'tl'],
      ['top-right', 'tr'],
      ['bottom-left', 'bl'],
      ['bottom-right', 'br'],
    ])
    const at = corners.map((c) => [share(c.element.style.left), share(c.element.style.top)])
    const expected = [
      [50, 25],
      [70, 25],
      [50, 40],
      [70, 40],
    ].map(([x, y]) => [(x! / 456) * 100, (y! / 304) * 100])
    at.forEach(([x, y], i) => {
      expect(x).toBeCloseTo(expected[i]![0]!, 9)
      expect(y).toBeCloseTo(expected[i]![1]!, 9)
    })
    expect(wrapper.get('button.roi').attributes('aria-label')).toBe('roi 40×30 at 100,50')
    for (const handle of wrapper.findAll('button')) {
      expect(handle.attributes('aria-describedby')).toBe('live-roi-keys')
      expect(handle.attributes('type')).toBe('button')
    }
    expect(wrapper.get('#live-roi-keys').text()).toBe('keys')
    // Followed through the transform as it zooms.
    const closer = zoomed(HALF, 2, { x: 0, y: 0 })
    const from = toDevice(closer, ROI)
    const wrapperCloser = layer({ view: closer, roi: ROI })
    const style = wrapperCloser.get<HTMLButtonElement>('button.roi').element.style
    expect(share(style.left)).toBeCloseTo((from.x / 456) * 100, 9)
    expect(share(style.top)).toBeCloseTo((from.y / 304) * 100, 9)
  })

  it('show no handles without an ROI', () => {
    const wrapper = layer({ crosshair: true })
    expect(wrapper.findAll('button')).toHaveLength(0)
    expect(wrapper.find('#live-roi-keys').exists()).toBe(false)
  })

  describe('the ROI', () => {
    /** A pointer event at CSS (`x`, `y`) on `target`; whether something outside heard it. */
    function pointer(
      target: Element,
      type: string,
      x: number,
      y: number,
      more: PointerEventInit = {},
    ) {
      let heard = false
      const listen = () => (heard = true)
      document.addEventListener(type, listen)
      target.dispatchEvent(
        new PointerEvent(type, {
          clientX: x,
          clientY: y,
          isPrimary: true,
          bubbles: true,
          ...more,
        }),
      )
      document.removeEventListener(type, listen)
      return heard
    }

    it('moves by a drag on it, in frame pixels, the pointer captured and the view not panned', async () => {
      const capture = vi
        .spyOn(Element.prototype, 'setPointerCapture')
        .mockImplementation(() => undefined)
      const wrapper = layer({ roi: ROI })
      const roi = wrapper.get('button.roi').element
      // A CSS pixel is four of the frame's.
      expect(pointer(roi, 'pointerdown', 30, 20, { button: 0, pointerId: 7 })).toBe(false)
      expect(capture).toHaveBeenCalledWith(7)
      expect(pointer(roi, 'pointermove', 35.2, 18)).toBe(false)
      expect(wrapper.emitted('roi')).toEqual([[{ ...ROI, x: 121, y: 42 }]])
      // From where the drag began, whether or not the parent passed the last step back.
      await wrapper.setProps({ roi: { ...ROI, x: 121, y: 42 } })
      pointer(wrapper.get('button.roi').element, 'pointermove', 40, 20)
      expect(wrapper.emitted('roi')?.at(-1)).toEqual([{ ...ROI, x: 140, y: 50 }])
      pointer(roi, 'pointerup', 40, 20)
      pointer(roi, 'pointermove', 60, 60)
      expect(wrapper.emitted('roi')).toHaveLength(2)
      // Another button, or a second pointer, moves nothing, and is the view's.
      expect(pointer(roi, 'pointerdown', 30, 20, { button: 2 })).toBe(true)
      pointer(roi, 'pointermove', 50, 50)
      expect(pointer(roi, 'pointerdown', 30, 20, { button: 0, isPrimary: false })).toBe(true)
      pointer(roi, 'pointermove', 50, 50)
      // Nor does a drag with Shift, on it or a corner: the view draws another.
      expect(pointer(roi, 'pointerdown', 30, 20, { button: 0, shiftKey: true })).toBe(true)
      pointer(roi, 'pointermove', 50, 50)
      const corner = wrapper.get('button[data-corner="top-left"]').element
      expect(pointer(corner, 'pointerdown', 25, 12.5, { button: 0, shiftKey: true })).toBe(true)
      pointer(corner, 'pointermove', 50, 50)
      expect(wrapper.emitted('roi')).toHaveLength(2)
    })

    it('stretches by a drag on a corner, the opposite one staying, and stops at 2 × 2', () => {
      const wrapper = layer({ roi: ROI })
      const corner = wrapper.get('button[data-corner="top-left"]').element
      pointer(corner, 'pointerdown', 25, 12.5, { button: 0 })
      pointer(corner, 'pointermove', 22.5, 15)
      expect(wrapper.emitted('roi')).toEqual([[{ x: 90, y: 60, width: 50, height: 20 }]])
      pointer(corner, 'pointermove', 100, 100)
      expect(wrapper.emitted('roi')?.at(-1)).toEqual([{ x: 138, y: 78, width: 2, height: 2 }])
      pointer(corner, 'pointercancel', 100, 100)
      pointer(corner, 'pointermove', 0, 0)
      expect(wrapper.emitted('roi')).toHaveLength(2)
    })

    it('moves, or stretches, by the arrows on the focused handle: a pixel, ten with Shift', () => {
      const wrapper = layer({ roi: ROI })
      const press = (selector: string, key: string, shiftKey = false) => {
        const event = new KeyboardEvent('keydown', {
          key,
          shiftKey,
          cancelable: true,
          bubbles: true,
        })
        wrapper.get(selector).element.dispatchEvent(event)
        return event.defaultPrevented
      }
      expect(press('button.roi', 'ArrowRight')).toBe(true)
      expect(press('button.roi', 'ArrowUp', true)).toBe(true)
      expect(press('button[data-corner="bottom-right"]', 'ArrowDown', true)).toBe(true)
      expect(press('button[data-corner="top-right"]', 'ArrowLeft')).toBe(true)
      expect(wrapper.emitted('roi')).toEqual([
        [{ ...ROI, x: 101 }],
        [{ ...ROI, y: 40 }],
        [{ ...ROI, height: 40 }],
        [{ ...ROI, width: 39 }],
      ])
      // Any other key is left to the page.
      expect(press('button.roi', 'Enter')).toBe(false)
      expect(press('button.corner', '+')).toBe(false)
      expect(wrapper.emitted('roi')).toHaveLength(4)
    })
  })
})

describe('what reads the statistics', () => {
  /** Twice as close, about a point off the canvas's corner: a frame pixel a device pixel, the
   * frame's (100, 50) at the canvas's corner, so no point is where it would be untransformed. */
  const CLOSE = zoomed(HALF, 2, { x: 100, y: 50 })

  it('draws the saturated cells where the transform puts them, as one path', () => {
    const cells = [
      { x: 0, y: 0, width: 19, height: 19 },
      { x: 456, y: 304, width: 38, height: 19 },
    ]
    const wrapper = layer({ view: CLOSE, saturated: cells })
    const svg = wrapper.get('svg[data-overlay="saturation"]')
    expect(svg.attributes('viewBox')).toBe('0 0 456 304')
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(svg.attributes('data-cells')).toBe('2')
    const at = (x: number, y: number) => toDevice(CLOSE, { x, y })
    const [a, b, c, d] = [at(0, 0), at(19, 19), at(456, 304), at(494, 323)]
    expect(svg.get('path').attributes('d')).toBe(
      `M${a.x} ${a.y}H${b.x}V${b.y}H${a.x}Z` + `M${c.x} ${c.y}H${d.x}V${d.y}H${c.x}Z`,
    )
    expect(layer({ view: CLOSE, saturated: [] }).get('path').attributes('d')).toBe('')
    expect(layer().find('[data-overlay="saturation"]').exists()).toBe(false)
  })

  describe('the profiles', () => {
    const point = { x: 100, y: 60 }
    /** Statistics through `at`, for the frame of 912 × 608, each cell's value its number. */
    const through = (at = point) =>
      ({
        seq: 9,
        full_scale: 1000,
        row: at.y,
        column: at.x,
        row_profile: [0, 1, 2].map((c) => Array.from({ length: 456 }, (_, k) => k + c)),
        column_profile: [0, 1, 2].map((c) => Array.from({ length: 304 }, (_, k) => 2 * k + c)),
      }) as unknown as LiveStatistics

    it('run through the middle of their point’s pixel, across and down the frame', () => {
      const wrapper = layer({ view: CLOSE, profiles: { point, statistics: undefined } })
      const svg = wrapper.get('svg[data-overlay="profiles"]')
      expect([svg.attributes('data-row'), svg.attributes('data-column')]).toEqual(['60', '100'])
      const lines = svg
        .findAll('line.line')
        .map((line) => ['x1', 'y1', 'x2', 'y2'].map((at) => Number(line.attributes(at))))
      const [from, to, at] = [
        toDevice(CLOSE, { x: 0, y: 0 }),
        toDevice(CLOSE, { x: 912, y: 608 }),
        toDevice(CLOSE, { x: 100.5, y: 60.5 }),
      ]
      expect(lines).toEqual([
        [from.x, at.y, to.x, at.y],
        [at.x, from.y, at.x, to.y],
      ])
      // Until the statistics are through it, no profile is drawn.
      expect(svg.attributes('data-profiles')).toBe('working')
      expect(svg.findAll('polyline')).toHaveLength(0)
      expect(layer().find('[data-overlay="profiles"]').exists()).toBe(false)
    })

    it('draw each colour’s values along the canvas’s edges once the statistics are through it', async () => {
      const wrapper = layer({
        view: CLOSE,
        profiles: { point, statistics: through({ x: 7, y: 60 }) },
      })
      expect(wrapper.get('svg[data-overlay="profiles"]').attributes('data-profiles')).toBe(
        'working',
      )
      await wrapper.setProps({ profiles: { point, statistics: through() } })
      const svg = wrapper.get('svg[data-overlay="profiles"]')
      expect(svg.attributes('data-profiles')).toBe('shown')
      expect(svg.attributes('data-seq')).toBe('9')
      const graph = (which: string, colour: string) =>
        svg
          .get(`polyline[data-profile="${which}"][data-colour="${colour}"]`)
          .attributes('points')!
          .split(' ')
          .map((p) => p.split(',').map(Number))
      // A fifth of the canvas's shorter side, 304 device pixels, at the full scale.
      const band = 304 * 0.2
      const row = graph('row', 'green')
      expect(row).toHaveLength(456)
      // Cell 10 is the frame's pixels 20 and 21: its middle at 21; its value 11 of 1,000.
      const near = (value: number) => Math.round(value * 100) / 100
      expect(row[10]).toEqual([near(toDevice(CLOSE, { x: 21, y: 0 }).x), near(304 - 0.011 * band)])
      const column = graph('column', 'blue')
      expect(column).toHaveLength(304)
      expect(column[3]).toEqual([near(456 - 0.008 * band), near(toDevice(CLOSE, { x: 0, y: 7 }).y)])
      // Each on a halo of its own.
      expect(svg.findAll('polyline.halo')).toHaveLength(6)
    })

    it('have a point the arrows move a pixel, ten with Shift, within the frame', async () => {
      const wrapper = layer({ profiles: { point, statistics: undefined } })
      const handle = wrapper.get('button[data-overlay="point"]')
      expect(handle.attributes('aria-label')).toBe('point 100,60')
      expect(handle.attributes('aria-describedby')).toBe('live-point-keys')
      // At its pixel's middle: 100.5 of 912 across.
      expect(share(handle.attributes('style')?.match(/left: ([\d.]+)%/)?.[1])).toBeCloseTo(
        (100.5 / 912) * 100,
        6,
      )
      const press = (key: string, shiftKey = false) => {
        const event = new KeyboardEvent('keydown', {
          key,
          shiftKey,
          cancelable: true,
          bubbles: true,
        })
        wrapper.get('button[data-overlay="point"]').element.dispatchEvent(event)
        return event.defaultPrevented
      }
      expect(press('ArrowLeft')).toBe(true)
      expect(press('ArrowDown', true)).toBe(true)
      expect(press('Enter')).toBe(false)
      expect(wrapper.emitted('point')).toEqual([[{ x: 99, y: 60 }], [{ x: 100, y: 70 }]])
      await wrapper.setProps({ profiles: { point: { x: 905, y: 0 }, statistics: undefined } })
      press('ArrowRight', true)
      press('ArrowUp')
      expect(wrapper.emitted('point')!.slice(2)).toEqual([[{ x: 911, y: 0 }], [{ x: 905, y: 0 }]])
    })
  })
})
