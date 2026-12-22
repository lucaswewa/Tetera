// The live view (P4.05a): the stream asked for at the view's size in device pixels, and again as
// it changes; each frame drawn fitted, and its numbers; what it says when frames are late, not
// coming, or refused; resting while hidden or without an area; and stopping as it goes. Drawn
// with WebGL2 where it is given, again once a lost context is back; and Start and Stop as the
// camera's `streaming` says (P4.05a′). Zoomed by the wheel and the keys, panned by dragging, the
// region shown asked for, and each frame drawn where the region it shows is (P4.05b). The
// overlays switched from its toolbar, and the ROI placed, drawn with Shift, held in the frame,
// and told to the server (P4.05b′). The ROI made the camera's own, and cleared, for a camera
// that takes one (P4.06a′). In µm: a frame pixel's size, the scale bar and the cursor (P4.06c′);
// and a double-click centring the point under it, through the calibration (P4.06c″). Steadied
// unless this browser was told otherwise, the switch sent and kept, and what was measured shown
// (P5.06c).
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { createI18n } from 'vue-i18n'
import { calibrationFor, cameraWorld, OBJECTIVES } from '../../../test/camera'
import { observing, valueOf } from '../../../test/sockets'
import { bitmap, fakePreviews, header } from '../../../test/preview'
import { fakeGl } from '../../../test/webgl'
import { PREVIEWS } from '../../api/preview/client'
import { KEPT, type Kept } from '../../host/storage'
import type { FrameHeader } from '../../api/preview/header'
import { useNotices } from '../../ui/notices'
import LiveView from './LiveView.vue'
import { middle, pixelAt, saturatedBoxes, type LiveStatistics } from './readings'
import { spanned, within } from './roi'
import { fitted, oneToOne, panned, placing, shown, toFrame, zoomed, zoomedAtCentre } from './view'
import type { Box, View } from './view'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        live: {
          start: 'start',
          starting: 'starting',
          stop: 'stop',
          stopping: 'stopping',
          stopped: 'stopped',
          waiting: 'waiting',
          stale: 'stale',
          refused: 'stopped: {why}',
          rateValue: '{rate} a second',
          ms: '{ms} ms',
          none: '—',
          zoomValue: '{percent}%',
          sizeValue: '{width}×{height} q{quality}',
          lowered: '{width}×{height} q{quality} lowered',
          refusedRegion: 'not taken: {why}',
          refusedPoint: 'point not taken: {why}',
          refusedCrop: 'crop not taken: {why}',
          um: '{length} µm',
          mm: '{length} mm',
          nominal: '{length} nominal',
          scale: 'scale {length}',
          uncalibrated: 'calibrate first',
          pixelCalibrated: '{size} µm calibrated',
          pixelNominal: '{size} µm nominal',
          cursorPixels: '{x},{y}',
          cursorValue: '{x},{y} {dx},{dy} µm',
          steadied: {
            off: 'off',
            learning: 'learning',
            steady: '{x}×{y} at {hz}',
            straight: '{x}×{y} at {hz} straight',
            passed: 'passed',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

let observed: ((entries: unknown[]) => void) | undefined
let drawn: unknown[][] = []
/** Whether the 2D canvas smoothed each image it drew. */
let smoothed: boolean[] = []
/** Whether the canvas gives WebGL2; and the context it gave, by hand. */
let givesGl = false
let gl: ReturnType<typeof fakeGl> | undefined

beforeEach(() => {
  drawn = []
  smoothed = []
  givesGl = false
  gl = undefined
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(callback: (entries: unknown[]) => void) {
        observed = callback
      }
      observe() {}
      disconnect() {}
    },
  )
  // happy-dom lays nothing out: the view's box 10 × 8 CSS pixels as it mounts.
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 10, 8))
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (
    this: HTMLCanvasElement,
    kind: string,
  ) {
    if (kind === 'webgl2') {
      if (!givesGl) return null
      gl = fakeGl(this)
      return gl.gl
    }
    const context = {
      canvas: this,
      clearRect: () => undefined,
      drawImage: (...args: unknown[]) => {
        drawn.push(args.slice(1))
        smoothed.push(context.imageSmoothingEnabled)
      },
      imageSmoothingEnabled: true,
      imageSmoothingQuality: 'low',
    }
    return context as unknown as CanvasRenderingContext2D
  } as never)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  vi.useRealTimers()
  Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
})

/** What the browser keeps, by hand. */
function keeping(given: Record<string, string> = {}) {
  const store = new Map(Object.entries(given))
  const kept: Kept = {
    read: (key) => store.get(key),
    keep: (key, value) => void store.set(key, value),
  }
  return { kept, store }
}

/** The view, there while `here` is, over previews by hand and a camera that streams while
 * `streaming`, its socket not yet open; the browser keeping `kept`. */
function view(streaming = true, kept: Kept = keeping().kept) {
  const { previews, last, workers } = fakePreviews()
  const world = cameraWorld(streaming)
  const pinia = createPinia()
  const here = ref(true)
  const wrapper = mount(
    defineComponent({
      setup: () => () => (here.value ? h(LiveView) : null),
    }),
    {
      global: {
        plugins: [strings(), pinia],
        provide: { ...world.provide, [PREVIEWS as symbol]: previews, [KEPT as symbol]: kept },
      },
    },
  )
  const live = () => wrapper.get('.live')
  const button = () => wrapper.get('.bar button')
  const notices = () => useNotices(pinia).history.map((n) => [n.level, n.text])
  const tells = (sequence: number, more: Partial<FrameHeader> = {}) =>
    last().tell({
      kind: 'frame',
      header: header({ sequence, ...more }),
      bitmap: bitmap(),
      waited: 2,
    })
  return { ...world, wrapper, worker: last, workers, live, tells, here, button, notices }
}

/** The view, the camera's socket open, telling whether it streams. */
async function camera(streaming: boolean) {
  const shown = view(streaming)
  await flushPromises()
  shown.socket().open()
  await flushPromises()
  return shown
}

describe('the live view', () => {
  it('asks for frames the size of the view in device pixels, and again as it changes', async () => {
    const { worker, live } = view()
    // At least 16 pixels each way.
    expect(worker().posted[0]).toMatchObject({
      kind: 'open',
      state: { width: 16, height: 16, steady: true },
    })
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 1500.4, blockSize: 999.6 }] }])
    expect(worker().posted.at(-1)).toEqual({
      kind: 'state',
      state: { width: 1500, height: 1000, steady: true },
    })
    vi.stubGlobal('devicePixelRatio', 2)
    observed!([{ contentRect: { width: 400, height: 5000 } }])
    expect(worker().posted.at(-1)).toEqual({
      kind: 'state',
      state: { width: 800, height: 8192, steady: true },
    })
    // The same size again asks for nothing.
    observed!([{ contentRect: { width: 400, height: 5000 } }])
    expect(worker().posted).toHaveLength(3)
    const canvas = live().get('canvas').element as HTMLCanvasElement
    expect([canvas.width, canvas.height]).toEqual([800, 8192])
  })

  it('draws each frame fitted, again as the view changes, and shows its numbers', async () => {
    const { live, tells, worker } = view()
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 912, blockSize: 304 }] }])
    tells(4, { latency: 41.6, width: 456, height: 304, quality: 80 })
    await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('1'))
    // A frame that doesn't say what it shows: fitted whole, and smoothed, though past one to one.
    expect(drawn).toEqual([[0, 0, 456, 304, 228, 0, 456, 304]])
    expect(smoothed).toEqual([true])
    expect(worker().posted.at(-1)).toEqual({ kind: 'drawn', sequence: 4 })
    expect(live().get('.numbers').text()).toMatch(
      /^live\.rate0\.0 a secondlive\.server42 mslive\.page\d+ mslive\.zoom—live\.size456×304 q80live\.pixel—live\.cursor—live\.steadiedLabel—$/,
    )
    expect(live().attributes('data-sequence')).toBe('4')
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 456, blockSize: 608 }] }])
    expect(drawn.at(-1)).toEqual([0, 0, 456, 304, 0, 152, 456, 304])
    tells(5, { lowered: true, quality: 40 })
    await vi.waitFor(() => expect(live().text()).toContain('q40 lowered'))
    // Twice its size: still smoothed, as nothing says where its pixels are.
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 912, blockSize: 608 }] }])
    expect(drawn.at(-1)).toEqual([0, 0, 456, 304, 0, 0, 912, 608])
    expect(smoothed.at(-1)).toBe(true)
  })

  it('steadies unless this browser said not to, sends and keeps the switch, and says what was measured', async () => {
    const browser = keeping()
    const { live, worker, tells } = view(true, browser.kept)
    const toggle = () => live().get('[data-steady-switch]')
    expect(toggle().attributes('aria-pressed')).toBe('true')
    expect(worker().posted[0]).toMatchObject({ kind: 'open', state: { steady: true } })
    const reading = () => live().get('[data-reading="steady"]')
    expect(reading().text()).toBe('live.steadiedLabel—')
    // As wide as its widest text, whatever it says, so that the bar doesn't wrap again; the
    // cursor's too.
    expect(reading().get('dd').attributes('data-widest')).toBe('88.8×88.8 at 88.8 straight')
    expect(live().get('[data-reading="cursor"] dd').attributes('data-widest')).toBe(
      '8888,8888 -8888.88,-8888.88 µm',
    )
    const said = [
      [{ state: 'learning', amplitude: { x: 0, y: 0 }, frequency: undefined }, 'learning'],
      [{ state: 'steady', amplitude: { x: 5.12, y: 2.66 }, frequency: 49.87 }, '5.1×2.7 at 49.9'],
      [
        { state: 'straight', amplitude: { x: 5.12, y: 2.66 }, frequency: 49.87 },
        '5.1×2.7 at 49.9 straight',
      ],
      [
        { state: 'straight', amplitude: { x: 1, y: 1 }, frequency: undefined },
        '1.0×1.0 at — straight',
      ],
      [{ state: 'passed', amplitude: { x: 0, y: 0 }, frequency: undefined }, 'passed'],
    ] as const
    for (const [i, [steady, text]] of said.entries()) {
      tells(i + 1, { steady })
      await vi.waitFor(() => expect(reading().text()).toBe(`live.steadiedLabel${text}`))
      expect(reading().attributes('data-steady')).toBe(steady.state)
    }
    // Off: asked for at once, and kept.
    await toggle().trigger('click')
    expect(toggle().attributes('aria-pressed')).toBe('false')
    expect(worker().posted.at(-1)).toEqual({
      kind: 'state',
      state: { width: 16, height: 16, steady: false },
    })
    expect(browser.store.get('tetera.live.steady')).toBe('off')
    tells(9, { steady: { state: 'off', amplitude: { x: 0, y: 0 }, frequency: undefined } })
    await vi.waitFor(() => expect(reading().text()).toBe('live.steadiedLabeloff'))
    // Another view in this browser starts off; on again, kept.
    const again = view(true, browser.kept)
    expect(again.worker().posted[0]).toMatchObject({ kind: 'open', state: { steady: false } })
    await again.live().get('[data-steady-switch]').trigger('click')
    expect(again.worker().posted.at(-1)).toMatchObject({ state: { steady: true } })
    expect(browser.store.get('tetera.live.steady')).toBe('on')
  })

  it('says frames are not coming, then late, and what stopped the stream, in its words', async () => {
    vi.useFakeTimers({
      toFake: ['setTimeout', 'clearTimeout', 'requestAnimationFrame', 'cancelAnimationFrame'],
    })
    const { live, tells, worker } = view()
    expect(live().find('.said').exists()).toBe(false)
    await vi.advanceTimersByTimeAsync(2_000)
    expect(live().get('[role="status"]').text()).toBe('waiting')
    tells(1)
    await vi.advanceTimersByTimeAsync(20)
    expect(live().find('.said').exists()).toBe(false)
    await vi.advanceTimersByTimeAsync(2_000)
    expect(live().get('[role="status"]').text()).toBe('stale')
    expect(live().attributes('data-stale')).toBe('true')
    worker().tell({ kind: 'refused', why: 'not a preview frame' })
    await flushPromises()
    expect(live().get('[role="alert"]').text()).toBe('stopped: not a preview frame')
  })

  it('names the view for those who hear it, and starts resting in a hidden page', async () => {
    const { live } = view()
    expect(live().get('canvas').attributes()).toMatchObject({
      role: 'img',
      'aria-label': 'live.label',
      tabindex: '0',
      'aria-describedby': 'live-keys',
    })
    expect(live().get('#live-keys').text()).toBe('live.keys')
    Object.defineProperty(document, 'visibilityState', { value: 'hidden', configurable: true })
    const hidden = view()
    expect(hidden.worker().posted).toEqual([])
    Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
    document.dispatchEvent(new Event('visibilitychange'))
    await flushPromises()
    expect(hidden.worker().kinds()).toEqual(['open'])
  })

  it('rests while the page is hidden, and opens again as it shows', async () => {
    const { worker } = view()
    const hide = (state: DocumentVisibilityState) => {
      Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
      document.dispatchEvent(new Event('visibilitychange'))
    }
    hide('hidden')
    await flushPromises()
    expect(worker().kinds()).toEqual(['open', 'rest'])
    hide('visible')
    await flushPromises()
    expect(worker().kinds()).toEqual(['open', 'rest', 'open'])
  })

  it('rests while it has no area, as when the shell hides its tab, and asks its size as it shows', async () => {
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(new DOMRect(0, 0, 0, 0))
    const { worker } = view()
    expect(worker().posted).toEqual([])
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 640, blockSize: 0 }] }])
    await flushPromises()
    expect(worker().posted).toEqual([])
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 640, blockSize: 480 }] }])
    await flushPromises()
    expect(worker().posted).toEqual([
      {
        kind: 'open',
        url: fakePreviews().previews.url,
        state: { width: 640, height: 480, steady: true },
      },
    ])
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 0, blockSize: 0 }] }])
    await flushPromises()
    expect(worker().kinds()).toEqual(['open', 'rest'])
  })

  it('stops as it goes: its socket closed, then its worker ended; its drawing let go', async () => {
    givesGl = true
    const { worker, here, workers } = view()
    here.value = false
    await flushPromises()
    expect(gl!.called('deleteProgram')).toHaveLength(1)
    expect(worker().kinds().at(-1)).toBe('close')
    worker().tell({ kind: 'closed' })
    await flushPromises()
    expect(worker().terminated).toBe(true)
    expect(workers).toHaveLength(1)
  })

  it('draws with WebGL2 where it is given, and the frame shown again once a lost context is back', async () => {
    givesGl = true
    const { live, tells } = view()
    await flushPromises()
    expect(live().attributes('data-renderer')).toBe('webgl2')
    tells(1)
    await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('1'))
    const uploads = () => gl!.called('texImage2D').map((args) => args.at(-1))
    expect(uploads()).toHaveLength(1)
    expect(drawn).toEqual([])
    gl!.lose()
    gl!.restore()
    expect(gl!.called('createProgram')).toHaveLength(2)
    expect(uploads()).toHaveLength(2)
    expect(uploads()[1]).toBe(uploads()[0])
  })

  it('is the 2D canvas where WebGL2 is refused', async () => {
    const { live } = view()
    await flushPromises()
    expect(live().attributes('data-renderer')).toBe('2d')
  })

  it('starts and stops the camera as its streaming says, reading it again after each', async () => {
    const { button, live, world, asked, release } = await camera(false)
    const reads = () => asked.filter((a) => a === 'GET /camera/streaming').length
    expect(button().text()).toBe('start')
    expect(button().attributes('disabled')).toBeUndefined()
    expect(live().get('[role="status"]').text()).toBe('stopped')
    world.holding = true
    const before = reads()
    await button().trigger('click')
    expect(button().text()).toBe('starting')
    expect(button().attributes('disabled')).toBeDefined()
    release()
    await flushPromises()
    expect(asked).toContain('POST /camera/start_streaming')
    expect(reads()).toBe(before + 1)
    expect(button().text()).toBe('stop')
    expect(button().attributes('disabled')).toBeUndefined()
    expect(live().find('.said').exists()).toBe(false)
    await button().trigger('click')
    expect(button().text()).toBe('stopping')
    await flushPromises()
    expect(asked).toContain('POST /camera/stop_streaming')
    expect(reads()).toBe(before + 2)
    expect(button().text()).toBe('start')
    expect(live().get('[role="status"]').text()).toBe('stopped')
  })

  it("waits, disabled, while the app doesn't know whether the camera streams; then follows it", async () => {
    const shown = view(true)
    expect(shown.button().text()).toBe('start')
    expect(shown.button().attributes('disabled')).toBeDefined()
    await flushPromises()
    expect(shown.button().text()).toBe('stop')
    shown.socket().open()
    await flushPromises()
    shown.world.streaming = false
    shown.tell()
    await flushPromises()
    expect(shown.button().text()).toBe('start')
    expect(shown.live().get('[role="status"]').text()).toBe('stopped')
    shown.state.value = 'lost'
    await flushPromises()
    expect(shown.button().attributes('disabled')).toBeDefined()
  })

  it("waits, disabled, once the server hasn't confirmed whether the camera streams for 5 s", async () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    const shown = view(false)
    await vi.advanceTimersByTimeAsync(0)
    shown.socket().open()
    shown.tell()
    await vi.advanceTimersByTimeAsync(0)
    expect(shown.button().attributes('disabled')).toBeUndefined()
    shown.socket().drop()
    await vi.advanceTimersByTimeAsync(4_900)
    expect(shown.button().attributes('disabled')).toBeUndefined()
    await vi.advanceTimersByTimeAsync(200)
    expect(shown.button().attributes('disabled')).toBeDefined()
  })

  it("makes a refusal a notice, in the server's words, and offers the button again", async () => {
    const { button, world, notices } = await camera(false)
    world.refusing = 'busy: a scan holds the camera'
    await button().trigger('click')
    await flushPromises()
    expect(notices()).toEqual([['failure', 'busy: a scan holds the camera']])
    expect(button().text()).toBe('start')
    expect(button().attributes('disabled')).toBeUndefined()
  })

  describe('zoomed and panned', () => {
    /** The simulator's small frame, 912 × 608, whole. */
    const FRAME = { width: 912, height: 608 }
    const WHOLE = { frame: FRAME, region: { x: 0, y: 0, ...FRAME } }
    const CANVAS = { width: 800, height: 600 }

    /** The view on an 800 × 600 canvas, its first frame drawn, saying it shows the whole frame;
     * the server's world as `given` makes it first. */
    async function zooming(
      box = new DOMRect(0, 0, 800, 600),
      given: (world: ReturnType<typeof cameraWorld>['world']) => void = () => undefined,
    ) {
      vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(box)
      const shown = view()
      given(shown.world)
      shown.tells(1, { shown: WHOLE })
      await vi.waitFor(() => expect(shown.live().attributes('data-drawn')).toBe('1'))
      const frame = () => shown.live().get('.frame')
      const states = () =>
        shown
          .worker()
          .posted.flatMap((message) => (message.kind === 'state' ? [message.state] : []))
      return { ...shown, frame, states, canvas: () => shown.live().get('canvas') }
    }

    /** A turn of the wheel at the canvas's point (`x`, `y`). happy-dom's wheel events have no
     * pointer, which a browser's do. */
    const wheel = (deltaY: number, x: number, y: number, deltaMode = 0) =>
      Object.defineProperties(new WheelEvent('wheel', { deltaY, deltaMode, cancelable: true }), {
        clientX: { value: x },
        clientY: { value: y },
      })
    const asked = (look: View) => ({ ...CANVAS, steady: true, roi: shown(look) })

    it('fits the frame first, and says its zoom', async () => {
      const { live, states, frame } = await zooming()
      expect(live().attributes('data-region')).toBe('whole')
      expect(live().attributes('data-frame')).toBe('912×608')
      expect(live().get('.numbers').text()).toContain('live.zoom88%')
      expect(Number(live().attributes('data-zoom'))).toBeCloseTo(800 / 912, 9)
      expect(states()).toEqual([])
      // Nothing to drag while it is all in view.
      expect(frame().classes()).not.toContain('zoomed')
    })

    it("takes the pointer to the canvas's device pixels, from the canvas's box", async () => {
      // A box of 400 × 300 CSS pixels at (100, 50), on a screen of two device pixels to one.
      vi.stubGlobal('devicePixelRatio', 2)
      const { frame, live, canvas } = await zooming(new DOMRect(100, 50, 400, 300))
      expect([canvas().attributes('width'), canvas().attributes('height')]).toEqual(['800', '600'])
      frame().element.dispatchEvent(wheel(-100, 400, 125))
      await flushPromises()
      const look = zoomed(fitted(FRAME, CANVAS), 1.25, { x: 600, y: 150 })
      expect(JSON.parse(live().attributes('data-region')!)).toEqual(shown(look))
    })

    it('zooms with the wheel about the pointer, a notch 1.25, and asks for the region shown', async () => {
      const { frame, live, states } = await zooming()
      const event = wheel(-100, 600, 150)
      frame().element.dispatchEvent(event)
      await flushPromises()
      expect(event.defaultPrevented).toBe(true)
      const look = zoomed(fitted(FRAME, CANVAS), 1.25, { x: 600, y: 150 })
      expect(Number(live().attributes('data-zoom'))).toBeCloseTo(look.scale, 9)
      expect(states()).toEqual([asked(look)])
      expect(JSON.parse(live().attributes('data-region')!)).toEqual(shown(look))
      // Lines, not pixels; four notches at most at once; and out again.
      frame().element.dispatchEvent(wheel(-3, 600, 150, 1))
      await flushPromises()
      const twice = zoomed(look, 1.25, { x: 600, y: 150 })
      expect(Number(live().attributes('data-zoom'))).toBeCloseTo(twice.scale, 9)
      frame().element.dispatchEvent(wheel(-10_000, 400, 300))
      await flushPromises()
      const flick = zoomed(twice, 1.25 ** 4, { x: 400, y: 300 })
      expect(Number(live().attributes('data-zoom'))).toBeCloseTo(flick.scale, 9)
      frame().element.dispatchEvent(wheel(100_000, 400, 300))
      await flushPromises()
      expect(Number(live().attributes('data-zoom'))).toBeCloseTo(flick.scale / 1.25 ** 4, 9)
    })

    it('asks the server at most every 100 ms, and then for the last region', async () => {
      const { frame, states } = await zooming()
      frame().element.dispatchEvent(wheel(-100, 600, 150))
      await flushPromises()
      frame().element.dispatchEvent(wheel(-100, 600, 150))
      frame().element.dispatchEvent(wheel(-100, 200, 450))
      await flushPromises()
      expect(states()).toHaveLength(1)
      const base = fitted(FRAME, CANVAS)
      const last = [
        [600, 150],
        [600, 150],
        [200, 450],
      ].reduce((look, [x, y]) => zoomed(look, 1.25, { x: x!, y: y! }), base)
      await vi.waitFor(() => expect(states()).toHaveLength(2))
      expect(states()[1]).toEqual(asked(last))
    })

    it('pans by dragging, the region following; not once the pointer is up', async () => {
      const { frame, live } = await zooming()
      frame().element.dispatchEvent(wheel(-300, 400, 300))
      await flushPromises()
      const look = zoomed(fitted(FRAME, CANVAS), 1.25 ** 3, { x: 400, y: 300 })
      const pointer = async (type: string, x: number, y: number, more: PointerEventInit = {}) => {
        frame().element.dispatchEvent(
          new PointerEvent(type, { clientX: x, clientY: y, isPrimary: true, ...more }),
        )
        await flushPromises()
      }
      await pointer('pointerdown', 400, 300, { button: 0 })
      expect(frame().classes()).toEqual(expect.arrayContaining(['zoomed', 'dragging']))
      await pointer('pointermove', 300, 250)
      const moved = panned(look, -100, -50)
      expect(JSON.parse(live().attributes('data-region')!)).toEqual(shown(moved))
      await pointer('pointerup', 300, 250)
      await pointer('pointermove', 100, 100)
      expect(JSON.parse(live().attributes('data-region')!)).toEqual(shown(moved))
      // Another button pans nothing.
      await pointer('pointerdown', 300, 250, { button: 2 })
      await pointer('pointermove', 600, 500)
      expect(JSON.parse(live().attributes('data-region')!)).toEqual(shown(moved))
    })

    it('zooms by the keys on the focused view: + and − about the middle, 0 fits, 1 one to one', async () => {
      const { canvas, live } = await zooming()
      const press = (key: string, more: KeyboardEventInit = {}) => {
        const event = new KeyboardEvent('keydown', {
          key,
          cancelable: true,
          bubbles: true,
          ...more,
        })
        canvas().element.dispatchEvent(event)
        return event.defaultPrevented
      }
      const zoom = () => Number(live().attributes('data-zoom'))
      const base = fitted(FRAME, CANVAS)
      expect(await press('+')).toBe(true)
      expect(zoom()).toBeCloseTo(zoomedAtCentre(base, 1.25).scale, 9)
      await press('=')
      await press('-')
      expect(zoom()).toBeCloseTo(zoomedAtCentre(base, 1.25).scale, 9)
      expect(await press('1')).toBe(true)
      expect(zoom()).toBeCloseTo(oneToOne(base).scale, 9)
      expect(JSON.parse(live().attributes('data-region')!)).toEqual(shown(oneToOne(base)))
      expect(await press('0')).toBe(true)
      expect(zoom()).toBeCloseTo(base.scale, 9)
      expect(live().attributes('data-region')).toBe('whole')
      // The arrows are the stage's; a key with Control or Alt is the browser's.
      expect(await press('ArrowLeft')).toBe(false)
      expect(await press('+', { ctrlKey: true })).toBe(false)
      expect(await press('1', { altKey: true })).toBe(false)
      expect(zoom()).toBeCloseTo(base.scale, 9)
    })

    it('draws each frame where the region it shows is, not where the view is now', async () => {
      const { frame, tells, live } = await zooming()
      frame().element.dispatchEvent(wheel(-300, 600, 150))
      await flushPromises()
      const look = zoomed(fitted(FRAME, CANVAS), 1.25 ** 3, { x: 600, y: 150 })
      // The first frame again, at once: the whole frame, a 456 × 304 image of it.
      const of = (at: ReturnType<typeof placing>) => {
        const { source: s, target: d } = at!
        return [s.x, s.y, s.width, s.height, d.x, d.y, d.width, d.height]
      }
      expect(drawn.at(-1)).toEqual(of(placing(look, { width: 456, height: 304 }, WHOLE.region)))
      // A frame of the region asked for, its pixels drawn as squares past one to one.
      const region = shown(look)!
      tells(2, { shown: { frame: FRAME, region }, width: region.width, height: region.height })
      await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('2'))
      expect(drawn.at(-1)).toEqual(of(placing(look, { width: 456, height: 304 }, region)))
      // Past one to one: squares.
      expect(look.scale).toBeGreaterThan(1)
      expect(smoothed.at(-1)).toBe(false)
    })

    it('fits afresh when the frame changes size, and does nothing before one says its size', async () => {
      const { frame, tells, live, states } = await zooming()
      frame().element.dispatchEvent(wheel(-300, 600, 150))
      await flushPromises()
      const bigger = { width: 1824, height: 1216 }
      tells(2, { shown: { frame: bigger, region: { x: 0, y: 0, ...bigger } } })
      await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('2'))
      expect(Number(live().attributes('data-zoom'))).toBeCloseTo(800 / 1824, 9)
      expect(live().attributes('data-region')).toBe('whole')
      await vi.waitFor(() => expect(states().at(-1)).toEqual({ ...CANVAS, steady: true }))
      // A view whose frames haven't said their size yet.
      const before = view()
      const box = before.live().get('.frame').element
      box.dispatchEvent(wheel(-100, 1, 1))
      await flushPromises()
      before
        .live()
        .get('canvas')
        .element.dispatchEvent(new KeyboardEvent('keydown', { key: '1' }))
      expect(before.live().attributes('data-zoom')).toBeUndefined()
      expect(before.worker().kinds()).toEqual(['open'])
    })

    it('keeps its zoom as the view changes size, asking once, at once, for the region shown there', async () => {
      vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
      const { frame, states } = await zooming()
      frame().element.dispatchEvent(wheel(-300, 400, 300))
      await flushPromises()
      const before = states().length
      // Within the wheel's 100 ms: a new size isn't held back.
      observed!([{ devicePixelContentBoxSize: [{ inlineSize: 1000, blockSize: 600 }] }])
      const look = zoomed(fitted(FRAME, CANVAS), 1.25 ** 3, { x: 400, y: 300 })
      const wider = { ...look, canvas: { width: 1000, height: 600 } }
      expect(states().slice(before)).toEqual([
        { width: 1000, height: 600, steady: true, roi: shown(wider) },
      ])
      await vi.advanceTimersByTimeAsync(200)
      expect(states()).toHaveLength(before + 1)
    })

    describe('its overlays', () => {
      const switchOf = (live: () => ReturnType<ReturnType<typeof view>['live']>, which: string) =>
        live().get(`[data-overlay-switch="${which}"]`)
      const roiOf = (live: () => ReturnType<ReturnType<typeof view>['live']>) => {
        const said = live().attributes('data-roi')
        return said === undefined ? undefined : (JSON.parse(said) as unknown)
      }
      /** The statistics' region written for `roi`, the profiles' point the server's own. */
      const told = (roi: Box | null, row: number | null = null, column: number | null = null) => ({
        roi,
        row,
        column,
      })
      /** A pointer event on the view's box at the canvas's (`x`, `y`). */
      const pointer = (target: Element, type: string, x: number, y: number, more = {}) => {
        target.dispatchEvent(
          new PointerEvent(type, { clientX: x, clientY: y, isPrimary: true, button: 0, ...more }),
        )
        return flushPromises()
      }

      it('are switched from the toolbar, each pressed while on', async () => {
        const { live } = await zooming()
        const group = live().get('[role="group"]')
        expect(group.attributes('aria-label')).toBe('live.overlays')
        expect(group.findAll('button').map((b) => b.attributes('data-overlay-switch'))).toEqual([
          'crosshair',
          'roi',
          'histogram',
          'saturation',
          'profiles',
        ])
        const crosshair = switchOf(live, 'crosshair')
        expect(crosshair.attributes('aria-pressed')).toBe('false')
        expect(live().find('[data-overlay="crosshair"]').exists()).toBe(false)
        await crosshair.trigger('click')
        expect(crosshair.attributes('aria-pressed')).toBe('true')
        expect(live().find('.frame [data-overlay="crosshair"]').exists()).toBe(true)
        expect(live().find('[data-overlay="roi"]').exists()).toBe(false)
        await crosshair.trigger('click')
        expect(crosshair.attributes('aria-pressed')).toBe('false')
        expect(live().find('[data-overlay="crosshair"]').exists()).toBe(false)
      })

      it('place the ROI in the middle of what is shown, tell the server, and take it back when off', async () => {
        const { live, world } = await zooming()
        await switchOf(live, 'roi').trigger('click')
        const middle = { x: 228, y: 152, width: 456, height: 304 }
        expect(roiOf(live)).toEqual(middle)
        expect(switchOf(live, 'roi').attributes('aria-pressed')).toBe('true')
        expect(live().find('.frame [data-overlay="roi"]').exists()).toBe(true)
        expect(live().find('.statistics').exists()).toBe(true)
        await vi.waitFor(() => expect(world.regions).toEqual([told(middle)]))
        await switchOf(live, 'roi').trigger('click')
        expect(roiOf(live)).toBeUndefined()
        expect(live().find('[data-overlay="roi"]').exists()).toBe(false)
        expect(live().find('.statistics').exists()).toBe(false)
        await vi.waitFor(() => expect(world.regions).toEqual([told(middle), told(null)]))
        // On again: placed afresh in what is shown now.
        live()
          .get('canvas')
          .element.dispatchEvent(new KeyboardEvent('keydown', { key: '1' }))
        await switchOf(live, 'roi').trigger('click')
        const look = oneToOne(fitted(FRAME, CANVAS))
        const seen = shown(look)!
        expect(roiOf(live)).toEqual(
          within(
            {
              x: seen.x + seen.width / 4,
              y: seen.y + seen.height / 4,
              width: seen.width / 2,
              height: seen.height / 2,
            },
            FRAME,
          ),
        )
      })

      it('draw the ROI afresh by a drag with Shift, told at most every 100 ms; without it, pan', async () => {
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        const { live, frame, world } = await zooming()
        const box = frame().element
        // Without the ROI, Shift pans: nothing to pan while it is all in view.
        await pointer(box, 'pointerdown', 100, 100, { shiftKey: true })
        await pointer(box, 'pointermove', 300, 250)
        await pointer(box, 'pointerup', 300, 250)
        expect(roiOf(live)).toBeUndefined()
        await switchOf(live, 'roi').trigger('click')
        await vi.waitFor(() => expect(world.regions).toHaveLength(1))
        await vi.advanceTimersByTimeAsync(200)
        const first = world.regions[0]
        const look = fitted(FRAME, CANVAS)
        await pointer(box, 'pointerdown', 100, 100, { shiftKey: true })
        // Three moves, 30 ms apart.
        await pointer(box, 'pointermove', 200, 150)
        await vi.advanceTimersByTimeAsync(30)
        await pointer(box, 'pointermove', 250, 200)
        await vi.advanceTimersByTimeAsync(30)
        await pointer(box, 'pointermove', 300, 250)
        const drawn = spanned(
          toFrame(look, { x: 100, y: 100 }),
          toFrame(look, { x: 300, y: 250 }),
          FRAME,
        )
        expect(roiOf(live)).toEqual(drawn)
        await pointer(box, 'pointerup', 300, 250)
        await pointer(box, 'pointermove', 500, 500)
        expect(roiOf(live)).toEqual(drawn)
        // The view didn't pan.
        expect(live().attributes('data-region')).toBe('whole')
        // Three moves within 100 ms: the first told at once, and the last as that time is up.
        const begun = spanned(
          toFrame(look, { x: 100, y: 100 }),
          toFrame(look, { x: 200, y: 150 }),
          FRAME,
        )
        await vi.advanceTimersByTimeAsync(200)
        await vi.waitFor(() => expect(world.regions).toEqual([first, told(begun), told(drawn)]))
        // Begun on the ROI, a drag with Shift draws another, too.
        const handle = live().get('[data-overlay="roi"]').element
        await pointer(handle, 'pointerdown', 250, 200, { shiftKey: true, bubbles: true })
        await pointer(box, 'pointermove', 150, 120)
        await pointer(box, 'pointerup', 150, 120)
        expect(roiOf(live)).toEqual(
          spanned(toFrame(look, { x: 250, y: 200 }), toFrame(look, { x: 150, y: 120 }), FRAME),
        )
      })

      it('write the ROI one write after another, so the last written is the last taken', async () => {
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        const { live, world, release } = await zooming()
        world.holding = true
        await switchOf(live, 'roi').trigger('click')
        await vi.waitFor(() => expect(world.regions).toHaveLength(1))
        const first = roiOf(live) as Box
        await live().get('[data-overlay="roi"]').trigger('keydown', { key: 'ArrowRight' })
        // Its time up, the move waits on the first write's answer.
        await vi.advanceTimersByTimeAsync(200)
        expect(world.regions).toEqual([told(first)])
        release()
        await vi.waitFor(() =>
          expect(world.regions).toEqual([told(first), told({ ...first, x: first.x + 1 })]),
        )
      })

      it('hold the ROI inside a frame that shrinks', async () => {
        const { live, tells } = await zooming()
        await switchOf(live, 'roi').trigger('click')
        const smaller = { width: 456, height: 304 }
        tells(2, { shown: { frame: smaller, region: { x: 0, y: 0, ...smaller } } })
        await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('2'))
        expect(roiOf(live)).toEqual(within({ x: 228, y: 152, width: 456, height: 304 }, smaller))
        expect(roiOf(live)).toEqual({ x: 0, y: 0, width: 456, height: 304 })
      })

      it('say when the server refuses the ROI, and take it from the server as the view goes', async () => {
        const { live, world, notices, here } = await zooming()
        world.refusingRegion = 'too big'
        await switchOf(live, 'roi').trigger('click')
        await vi.waitFor(() => expect(notices()).toHaveLength(1))
        expect(notices()[0]![0]).toBe('warning')
        expect(notices()[0]![1]).toMatch(/^not taken: .*too big/)
        here.value = false
        await vi.waitFor(() => expect(world.regions.at(-1)).toEqual(told(null)))
      })

      /** Statistics of the frame of 912 × 608, through `at`: its first two cells saturated. */
      const statisticsThrough = (at = middle(FRAME), seq = 3) =>
        ({
          seq,
          full_scale: 255,
          histogram: [
            [1, 2, 3],
            [4, 5, 6],
            [7, 8, 9],
          ],
          mask: [48, 32],
          saturated: [true, true, ...Array(48 * 32 - 2).fill(false)],
          saturated_fraction: 0.001,
          row: at.y,
          column: at.x,
          row_profile: [0, 1, 2].map(() => Array(456).fill(100)),
          column_profile: [0, 1, 2].map(() => Array(304).fill(50)),
          region: { x: 0, y: 0, ...FRAME },
          roi: [],
        }) as unknown as LiveStatistics

      it('follow the statistics only while one that reads them is on, and draw them', async () => {
        const { live, previewSocket } = await zooming()
        expect(live().find('[data-overlay="histogram"]').exists()).toBe(false)
        await switchOf(live, 'histogram').trigger('click')
        await flushPromises()
        const socket = previewSocket()
        socket.open()
        await flushPromises()
        expect(socket.sent).toContainEqual(observing('statistics'))
        socket.tell(valueOf('statistics', statisticsThrough()))
        await flushPromises()
        expect(live().findAll('.frame [data-overlay="histogram"] polyline')).toHaveLength(3)
        await switchOf(live, 'saturation').trigger('click')
        await switchOf(live, 'profiles').trigger('click')
        const cells = saturatedBoxes([48, 32], statisticsThrough().saturated, FRAME)
        expect(cells).toEqual([{ x: 0, y: 0, width: 38, height: 19 }])
        expect(live().get('[data-overlay="saturation"]').attributes('data-cells')).toBe('1')
        // Through the frame's middle, as the server's are.
        expect(live().attributes('data-point')).toBe('456,304')
        expect(live().get('[data-overlay="profiles"]').attributes('data-profiles')).toBe('shown')
        // Each switched off: no longer followed, and none drawn.
        for (const overlay of ['histogram', 'saturation'])
          await switchOf(live, overlay).trigger('click')
        await flushPromises()
        expect(socket.closedBy).toBeUndefined()
        await switchOf(live, 'profiles').trigger('click')
        await flushPromises()
        expect(socket.closedBy).toEqual({ code: 1000, reason: 'no one follows the Thing' })
        // And none opened after it.
        expect(previewSocket()).toBe(socket)
        expect(live().find('[data-overlay="saturation"]').exists()).toBe(false)
        expect(live().find('[data-overlay="profiles"]').exists()).toBe(false)
        expect(live().attributes('data-point')).toBeUndefined()
      })

      it('stop following the statistics as the view goes', async () => {
        const { live, previewSocket, here } = await zooming()
        await switchOf(live, 'histogram').trigger('click')
        await flushPromises()
        const socket = previewSocket()
        socket.open()
        await flushPromises()
        expect(socket.sent).toContainEqual(observing('statistics'))
        here.value = false
        await flushPromises()
        expect(socket.closedBy).toEqual({ code: 1000, reason: 'no one follows the Thing' })
      })

      it('pick the profiles’ point by a click, not a drag, and write it with the ROI', async () => {
        vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
        const { live, frame, world } = await zooming()
        const box = frame().element
        const look = fitted(FRAME, CANVAS)
        // Without the profiles, a click picks nothing, and tells the server nothing.
        await pointer(box, 'pointerdown', 100, 100)
        await pointer(box, 'pointerup', 100, 100)
        await vi.advanceTimersByTimeAsync(200)
        expect(world.regions).toEqual([])
        // Switched on, they run through the middle, and the server is told so: its row and column
        // may be a point another page left.
        await switchOf(live, 'profiles').trigger('click')
        expect(live().attributes('data-point')).toBe('456,304')
        await vi.advanceTimersByTimeAsync(200)
        expect(world.regions).toEqual([told(null)])
        // A click may move a little.
        await pointer(box, 'pointerdown', 100, 100)
        await pointer(box, 'pointerup', 103, 102)
        const picked = pixelAt(toFrame(look, { x: 103, y: 102 }), FRAME)
        expect(live().attributes('data-point')).toBe(`${picked.x},${picked.y}`)
        await vi.advanceTimersByTimeAsync(200)
        expect(world.regions.at(-1)).toEqual(told(null, picked.y, picked.x))
        // Further, it is a drag; and a cancelled press is neither.
        await pointer(box, 'pointerdown', 300, 300)
        await pointer(box, 'pointermove', 310, 300)
        await pointer(box, 'pointerup', 310, 300)
        await pointer(box, 'pointerdown', 300, 300)
        await pointer(box, 'pointercancel', 300, 300)
        expect(live().attributes('data-point')).toBe(`${picked.x},${picked.y}`)
        // A click on the histogram's panel is its own: it picks nothing.
        await switchOf(live, 'histogram').trigger('click')
        const panel = live().get('[data-overlay="histogram"] button').element
        for (const type of ['pointerdown', 'pointerup'])
          panel.dispatchEvent(
            new PointerEvent(type, {
              bubbles: true,
              button: 0,
              isPrimary: true,
              clientX: 5,
              clientY: 5,
            }),
          )
        expect(live().attributes('data-point')).toBe(`${picked.x},${picked.y}`)
        await switchOf(live, 'histogram').trigger('click')
        // The ROI and the point, written whole.
        await switchOf(live, 'roi').trigger('click')
        await vi.advanceTimersByTimeAsync(200)
        const placed = roiOf(live) as Box
        expect(world.regions.at(-1)).toEqual(told(placed, picked.y, picked.x))
        // The arrows on its handle move it.
        await live().get('[data-overlay="point"]').trigger('keydown', { key: 'ArrowUp' })
        expect(live().attributes('data-point')).toBe(`${picked.x},${picked.y - 1}`)
        await vi.advanceTimersByTimeAsync(200)
        expect(world.regions.at(-1)).toEqual(told(placed, picked.y - 1, picked.x))
        // Off, the server's own; on again, through the middle.
        await switchOf(live, 'profiles').trigger('click')
        await vi.advanceTimersByTimeAsync(200)
        expect(world.regions.at(-1)).toEqual(told(placed))
        await switchOf(live, 'profiles').trigger('click')
        expect(live().attributes('data-point')).toBe('456,304')
      })

      it('hold the point inside a frame that shrinks', async () => {
        const { live, frame, tells } = await zooming()
        await switchOf(live, 'profiles').trigger('click')
        await pointer(frame().element, 'pointerdown', 790, 590)
        await pointer(frame().element, 'pointerup', 790, 590)
        // Past the frame's foot, the last row.
        const picked = pixelAt(toFrame(fitted(FRAME, CANVAS), { x: 790, y: 590 }), FRAME)
        expect(picked.y).toBe(607)
        expect(live().attributes('data-point')).toBe(`${picked.x},${picked.y}`)
        const smaller = { width: 456, height: 304 }
        tells(2, { shown: { frame: smaller, region: { x: 0, y: 0, ...smaller } } })
        await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('2'))
        expect(live().attributes('data-point')).toBe('455,303')
      })

      it('say when the server refuses the point, and take it from the server as the view goes', async () => {
        const { live, frame, world, notices, here } = await zooming()
        await switchOf(live, 'profiles').trigger('click')
        await vi.waitFor(() => expect(world.regions).toHaveLength(1))
        world.refusingRegion = 'past it'
        await pointer(frame().element, 'pointerdown', 50, 50)
        await pointer(frame().element, 'pointerup', 50, 50)
        await vi.waitFor(() => expect(notices()).toHaveLength(1))
        expect(notices()[0]![1]).toMatch(/^point not taken: .*past it/)
        here.value = false
        await vi.waitFor(() => expect(world.regions.at(-1)).toEqual(told(null)))
      })

      describe("and the camera's own ROI", () => {
        const cropOf = (live: () => ReturnType<ReturnType<typeof view>['live']>, which: string) =>
          live().get(`[data-crop="${which}"]`)
        type World = ReturnType<typeof view>['world']
        /** The view on an 800 × 600 canvas, the camera reading out the whole of mode 0, 912 ×
         * 608, its first frame `first` drawn whole, and its socket open and telling it;
         * `arrange` changes the camera first, before the view reads it. */
        async function cropping(arrange: (world: World) => void = () => undefined, first = FRAME) {
          vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(
            new DOMRect(0, 0, 800, 600),
          )
          const shown = view()
          shown.world.config = { ...shown.world.config, mode: 0 }
          arrange(shown.world)
          shown.tells(1, { shown: { frame: first, region: { x: 0, y: 0, ...first } } })
          await vi.waitFor(() => expect(shown.live().attributes('data-drawn')).toBe('1'))
          shown.socket().open()
          await flushPromises()
          shown.tellConfigured()
          await vi.waitFor(() => expect(shown.live().find('[data-crop="roi"]').exists()).toBe(true))
          return { ...shown, frame: () => shown.live().get('.frame') }
        }
        /** The camera now reading out `roi`, told, and its first frame, `frame` in size. */
        async function nowReads(
          shown: Awaited<ReturnType<typeof cropping>>,
          roi: Box | null,
          frame: { width: number; height: number },
          sequence: number,
        ) {
          shown.world.config = { ...shown.world.config, roi }
          shown.tellConfigured()
          shown.tells(sequence, { shown: { frame, region: { x: 0, y: 0, ...frame } } })
          await vi.waitFor(() => expect(shown.live().attributes('data-drawn')).toBe(`${sequence}`))
        }

        it('are offered for a camera that takes one: Crop once the ROI is on, Whole once it is set', async () => {
          const { live, world, tellConfigured } = await cropping()
          const group = live().get('.sensor')
          expect(group.attributes()).toMatchObject({ role: 'group', 'aria-label': 'live.sensor' })
          expect(group.findAll('button').map((b) => b.text())).toEqual([
            'live.cropToRoi',
            'live.wholeSensor',
          ])
          expect(cropOf(live, 'roi').attributes('disabled')).toBeDefined()
          expect(cropOf(live, 'whole').attributes('disabled')).toBeDefined()
          await switchOf(live, 'roi').trigger('click')
          expect(cropOf(live, 'roi').attributes('disabled')).toBeUndefined()
          world.config = { ...world.config, roi: { x: 0, y: 0, width: 456, height: 304 } }
          tellConfigured()
          await flushPromises()
          expect(cropOf(live, 'whole').attributes('disabled')).toBeUndefined()
        })

        it('are not offered for a camera that takes none', async () => {
          vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(
            new DOMRect(0, 0, 800, 600),
          )
          const { live, world, tells, asked } = view()
          world.capabilities.roi_step = null
          tells(1, { shown: WHOLE })
          await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('1'))
          await vi.waitFor(() => expect(asked).toContain('GET /camera/capabilities'))
          await flushPromises()
          expect(live().find('.sensor').exists()).toBe(false)
        })

        it("crop to the view's ROI, a crop inside a crop where it shows, and back to the whole sensor", async () => {
          const shown = await cropping()
          const { live, world } = shown
          await switchOf(live, 'roi').trigger('click')
          // The ROI placed in the middle, on the step already: the camera's as it is.
          expect(roiOf(live)).toEqual({ x: 228, y: 152, width: 456, height: 304 })
          await cropOf(live, 'roi').trigger('click')
          await vi.waitFor(() =>
            expect(world.written).toEqual([['roi', { x: 228, y: 152, width: 456, height: 304 }]]),
          )
          // The cropped frame comes: the view fits it, and the ROI is placed afresh on it.
          const cut = { width: 456, height: 304 }
          await nowReads(shown, { x: 228, y: 152, ...cut }, cut, 2)
          expect(live().attributes('data-frame')).toBe('456×304')
          expect(roiOf(live)).toEqual({ x: 114, y: 76, width: 228, height: 152 })
          // A crop inside it is offset by the region read out now.
          await cropOf(live, 'roi').trigger('click')
          await vi.waitFor(() =>
            expect(world.written.at(-1)).toEqual([
              'roi',
              { x: 228 + 114, y: 152 + 76, width: 228, height: 152 },
            ]),
          )
          await nowReads(
            shown,
            { x: 342, y: 228, width: 228, height: 152 },
            { width: 228, height: 152 },
            3,
          )
          // Written with the configuration: teta-wot takes a body of `null` for none.
          await cropOf(live, 'whole').trigger('click')
          await vi.waitFor(() =>
            expect(world.written.at(-1)).toEqual(['config', { ...world.config, roi: null }]),
          )
          await nowReads(shown, null, FRAME, 4)
          expect(live().attributes('data-frame')).toBe('912×608')
          expect(roiOf(live)).toEqual({ x: 228, y: 152, width: 456, height: 304 })
          expect(cropOf(live, 'whole').attributes('disabled')).toBeDefined()
          // A new size no crop here made, as a mode chosen elsewhere: the ROI held within it.
          const other = { width: 456, height: 304 }
          shown.tells(5, { shown: { frame: other, region: { x: 0, y: 0, ...other } } })
          await vi.waitFor(() => expect(live().attributes('data-drawn')).toBe('5'))
          expect(roiOf(live)).toEqual(within({ x: 228, y: 152, width: 456, height: 304 }, other))
        })

        it('widen an ROI off the step outward to it', async () => {
          const { live, world, frame } = await cropping()
          await switchOf(live, 'roi').trigger('click')
          // Drawn with Shift from (101, 51) to (300, 250) on the fitted frame: odd pixels.
          const look = fitted(FRAME, CANVAS)
          const from = toFrame(look, { x: 101, y: 51 })
          const to = toFrame(look, { x: 300, y: 250 })
          await pointer(frame().element, 'pointerdown', 101, 51, { shiftKey: true })
          await pointer(frame().element, 'pointermove', 300, 250, { shiftKey: true })
          await pointer(frame().element, 'pointerup', 300, 250, { shiftKey: true })
          const drawnRoi = spanned(from, to, FRAME)
          expect(roiOf(live)).toEqual(drawnRoi)
          await cropOf(live, 'roi').trigger('click')
          const even = (n: number) => Math.floor(n / 2) * 2
          const x = even(drawnRoi.x)
          const y = even(drawnRoi.y)
          await vi.waitFor(() =>
            expect(world.written.at(-1)).toEqual([
              'roi',
              {
                x,
                y,
                width: Math.ceil((drawnRoi.x + drawnRoi.width) / 2) * 2 - x,
                height: Math.ceil((drawnRoi.y + drawnRoi.height) / 2) * 2 - y,
              },
            ]),
          )
        })

        it('hold the region inside the sensor of the mode read out', async () => {
          // Mode 2, 304 × 202, on a step of 4: its last whole step down ends at row 200.
          const two = { width: 304, height: 202 }
          const { live, world, frame } = await cropping((w) => {
            w.capabilities.roi_step = [4, 4]
            w.config = { ...w.config, mode: 2 }
          }, two)
          await switchOf(live, 'roi').trigger('click')
          // Drawn with Shift from the middle past the canvas's corner: to the frame's.
          const look = fitted(two, CANVAS)
          const drawnRoi = spanned(
            toFrame(look, { x: 400, y: 300 }),
            toFrame(look, { x: 799, y: 599 }),
            two,
          )
          await pointer(frame().element, 'pointerdown', 400, 300, { shiftKey: true })
          await pointer(frame().element, 'pointermove', 799, 599, { shiftKey: true })
          await pointer(frame().element, 'pointerup', 799, 599, { shiftKey: true })
          expect(roiOf(live)).toEqual(drawnRoi)
          expect(drawnRoi.y + drawnRoi.height).toBe(202)
          await cropOf(live, 'roi').trigger('click')
          const x = Math.floor(drawnRoi.x / 4) * 4
          const y = Math.floor(drawnRoi.y / 4) * 4
          await vi.waitFor(() =>
            expect(world.written.at(-1)).toEqual([
              'roi',
              { x, y, width: 304 - x, height: 200 - y },
            ]),
          )
        })

        it('take one crop at a time, Crop disabled until the camera answers', async () => {
          const { live, world, release } = await cropping()
          await switchOf(live, 'roi').trigger('click')
          world.holding = true
          await cropOf(live, 'roi').trigger('click')
          await vi.waitFor(() => expect(world.written).toHaveLength(1))
          expect(cropOf(live, 'roi').attributes('disabled')).toBeDefined()
          await cropOf(live, 'roi').trigger('click')
          release()
          await flushPromises()
          expect(world.written).toHaveLength(1)
          expect(cropOf(live, 'roi').attributes('disabled')).toBeUndefined()
        })

        it('have no ROI to crop once it is switched off, even one being drawn', async () => {
          const { live, frame } = await cropping()
          await switchOf(live, 'roi').trigger('click')
          await pointer(frame().element, 'pointerdown', 100, 100, { shiftKey: true })
          await pointer(frame().element, 'pointermove', 300, 250, { shiftKey: true })
          expect(roiOf(live)).toBeDefined()
          await switchOf(live, 'roi').trigger('click')
          await pointer(frame().element, 'pointermove', 400, 300, { shiftKey: true })
          await pointer(frame().element, 'pointerup', 400, 300, { shiftKey: true })
          expect(roiOf(live)).toBeUndefined()
          expect(cropOf(live, 'roi').attributes('disabled')).toBeDefined()
        })

        it('read the capabilities once in ten minutes, not each second: they do not change', async () => {
          vi.useFakeTimers({
            toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'],
          })
          const { asked } = view()
          const reads = () => asked.filter((a) => a === 'GET /camera/capabilities').length
          await vi.advanceTimersByTimeAsync(100)
          expect(reads()).toBe(1)
          await vi.advanceTimersByTimeAsync(5_000)
          expect(reads()).toBe(1)
        })

        it('say when the camera refuses the crop, in its words, and keep the ROI', async () => {
          const { live, world, notices } = await cropping()
          await switchOf(live, 'roi').trigger('click')
          world.refusingSetting.roi = 'busy: scan is using the camera, as job 7'
          await cropOf(live, 'roi').trigger('click')
          await vi.waitFor(() => expect(notices()).toHaveLength(1))
          expect(notices()[0]).toEqual([
            'warning',
            expect.stringMatching(/^crop not taken: .*busy: scan is using the camera, as job 7/),
          ])
          expect(roiOf(live)).toEqual({ x: 228, y: 152, width: 456, height: 304 })
          expect(cropOf(live, 'roi').attributes('disabled')).toBeUndefined()
        })
      })
    })
    describe('in µm', () => {
      const reading = (live: ReturnType<typeof view>['live'], name: string) =>
        live().get(`[data-reading="${name}"] dd`).text()
      /** The scale bar's length, µm, and its width, CSS pixels. */
      const bar = (shown: { live: ReturnType<typeof view>['live'] }) => {
        const scale = shown.live().get('.scale')
        const width = /inline-size: ([\d.]+)px/.exec(scale.get('.bar').attributes('style') ?? '')
        return { length: Number(scale.attributes('data-length')), width: Number(width?.[1]) }
      }

      it("says a frame pixel's size, nominal, with a scale bar that follows the zoom, the objective and the binning; none without an objective", async () => {
        const shown = await zooming()
        const { live, world, frame, fake, tellObjective, socket, tellConfigured } = shown
        expect(reading(live, 'pixel')).toBe('—')
        expect(live().find('.scale').exists()).toBe(false)
        world.objective = OBJECTIVES['20x']
        fake.last('objective').open()
        await flushPromises()
        // Mode 1, binned 2 × 2 by the mode: a frame pixel 2.4 × 2 / 20 µm.
        expect(reading(live, 'pixel')).toBe('0.24 µm nominal')
        expect(Number(live().attributes('data-pixel'))).toBeCloseTo(0.24, 12)
        expect(live().attributes('data-nominal')).toBe('true')
        // Fitted, 800 / 912 CSS pixels a frame pixel: 60 of them are 16.4 µm, so 20 µm.
        const fit = 800 / 912
        expect(bar(shown).length).toBe(20)
        expect(bar(shown).width).toBeCloseTo((20 / 0.24) * fit, 9)
        expect(live().get('.scale').attributes('aria-label')).toBe('scale 20 µm nominal')
        // Zoomed in 1.25³: 60 CSS pixels are 8.4 µm, so 10.
        frame().element.dispatchEvent(wheel(-300, 400, 300))
        await flushPromises()
        expect(bar(shown).length).toBe(10)
        expect(bar(shown).width).toBeCloseTo((10 / 0.24) * fit * 1.25 ** 3, 9)
        // 10x fitted: each µm doubles.
        world.objective = OBJECTIVES['10x']
        tellObjective()
        await flushPromises()
        expect(reading(live, 'pixel')).toBe('0.48 µm nominal')
        expect(bar(shown).length).toBe(20)
        // Binned 2 × 2 by the camera too: doubled again.
        world.config = { ...world.config, binning: { x: 2, y: 2 } }
        socket().open()
        tellConfigured()
        await flushPromises()
        expect(reading(live, 'pixel')).toBe('0.96 µm nominal')
        expect(bar(shown).length).toBe(50)
        expect(bar(shown).width).toBeGreaterThanOrEqual(60)
        // None fitted: no µm.
        world.objective = null
        tellObjective()
        await flushPromises()
        expect(reading(live, 'pixel')).toBe('—')
        expect(live().find('.scale').exists()).toBe(false)
      })

      it("measures the bar in CSS pixels on a dense screen, and again as the screen's density changes", async () => {
        // A box of 400 × 300 CSS pixels on a screen of two device pixels to one: a canvas of
        // 800 × 600, the frame fitted at 400 / 912 CSS pixels a frame pixel.
        vi.stubGlobal('devicePixelRatio', 2)
        const shown = await zooming(new DOMRect(0, 0, 400, 300), (world) => {
          world.objective = OBJECTIVES['20x']
        })
        await flushPromises()
        // 0.24 µm a frame pixel: 60 CSS pixels are 32.8 µm, so 50, 91.2 CSS pixels.
        expect(bar(shown).length).toBe(50)
        expect(bar(shown).width).toBeCloseTo((50 / 0.24) * (400 / 912), 9)
        // The window moved to a screen of one to one: the canvas 400 × 300, the bar the same.
        vi.stubGlobal('devicePixelRatio', 1)
        observed!([{ contentRect: { width: 400, height: 300 } }])
        await flushPromises()
        expect(shown.canvas().attributes('width')).toBe('400')
        expect(bar(shown).length).toBe(50)
        expect(bar(shown).width).toBeCloseTo((50 / 0.24) * (400 / 912), 9)
      })

      it('says a scale bar of 1 mm and more in mm', async () => {
        const shown = await zooming(undefined, (world) => {
          world.objective = { ...OBJECTIVES['10x'], magnification: 0.01 }
        })
        await flushPromises()
        // A frame pixel 480 µm: 60 CSS pixels are 32.8 mm, so 50.
        expect(bar(shown).length).toBe(50_000)
        expect(shown.live().get('.scale').text()).toBe('50 mm nominal')
      })

      it('takes the calibration for the objective fitted, read again as the objective changes and as a hardware job ends', async () => {
        const shown = await zooming(undefined, (world) => {
          world.objective = OBJECTIVES['20x']
          world.calibration = calibrationFor('20x', 0.1187)
        })
        const { live, world, fake, tellObjective, tellActive, asked } = shown
        await flushPromises()
        const reads = () => asked.filter((a) => a === 'GET /calibration/current').length
        // Mode 1: its sensor pixel, 0.1187 µm, binned 2 × 2.
        expect(reading(live, 'pixel')).toBe('0.237 µm calibrated')
        expect(live().attributes('data-nominal')).toBe('false')
        expect(live().get('.scale').attributes('data-nominal')).toBe('false')
        expect(live().get('.scale').text()).toBe('20 µm')
        // 10x fitted: the calibration read again, the 10x's none yet, so nominal.
        const before = reads()
        world.objective = OBJECTIVES['10x']
        world.calibration = null
        fake.last('objective').open()
        await flushPromises()
        tellObjective()
        await flushPromises()
        expect(reads()).toBeGreaterThan(before)
        expect(reading(live, 'pixel')).toBe('0.48 µm nominal')
        // A compute job ending reads nothing; a hardware job, a calibration, ending reads it.
        world.active = [
          { id: 'a', kind: 'compute', name: 'stitch', state: 'running' },
          { id: 'b', kind: 'hardware', name: 'pixel size', state: 'running' },
        ]
        fake.last('jobs').open()
        await flushPromises()
        tellActive()
        await flushPromises()
        const running = reads()
        world.active = [world.active[1]!]
        tellActive()
        await flushPromises()
        expect(reads()).toBe(running)
        world.calibration = calibrationFor('10x', 0.2375)
        world.active = []
        tellActive()
        await flushPromises()
        expect(reads()).toBe(running + 1)
        expect(reading(live, 'pixel')).toBe('0.475 µm calibrated')
      })

      it('takes no calibration for another objective than the one fitted', async () => {
        const shown = await zooming(undefined, (world) => {
          world.objective = OBJECTIVES['10x']
          world.calibration = calibrationFor('20x', 0.1187)
        })
        await flushPromises()
        expect(reading(shown.live, 'pixel')).toBe('0.48 µm nominal')
      })

      it("says the cursor's place in frame pixels, and in µm from the middle once a pixel's size is known; nothing off the frame", async () => {
        const shown = await zooming()
        const { live, frame, world, fake } = shown
        const pointer = async (type: string, x: number, y: number) => {
          frame().element.dispatchEvent(
            new PointerEvent(type, { clientX: x, clientY: y, isPrimary: true }),
          )
          await flushPromises()
        }
        expect(reading(live, 'cursor')).toBe('—')
        // The canvas's middle is the frame's, 456, 304.
        await pointer('pointermove', 400, 300)
        expect(reading(live, 'cursor')).toBe('456,304')
        expect(live().attributes('data-cursor')).toBe('456,304')
        world.objective = OBJECTIVES['20x']
        fake.last('objective').open()
        await flushPromises()
        // A frame pixel 0.24 µm: the pixel's middle half of one from the frame's.
        expect(reading(live, 'cursor')).toBe('456,304 0.1,0.1 µm')
        // Near the left edge: 390 CSS pixels left, 444.6 frame pixels.
        await pointer('pointermove', 10, 300)
        expect(reading(live, 'cursor')).toBe('11,304 -106.7,0.1 µm')
        // The frame fitted leaves 33 CSS pixels above it: off the frame there.
        await pointer('pointermove', 400, 10)
        expect(reading(live, 'cursor')).toBe('—')
        await pointer('pointermove', 400, 300)
        await pointer('pointerleave', 400, 300)
        expect(reading(live, 'cursor')).toBe('—')
        expect(live().attributes('data-cursor')).toBeUndefined()
      })

      describe('a double-click', () => {
        const double = async (
          { frame }: { frame: () => { element: Element } },
          x: number,
          y: number,
        ) => {
          const event = new MouseEvent('dblclick', { clientX: x, clientY: y, bubbles: true })
          frame().element.dispatchEvent(event)
          await flushPromises()
        }

        it("centres the point under it through the calibration's matrix, the mode's and the camera's binning taken out", async () => {
          const shown = await zooming(undefined, (world) => {
            world.objective = OBJECTIVES['20x']
            world.calibration = calibrationFor('20x', 0.1187)
            world.config = { ...world.config, binning: { x: 2, y: 2 } }
          })
          await flushPromises()
          // 200 CSS pixels right of the frame's middle and 100 above it: 228 and −114 frame
          // pixels, of 2 × 2 sensor pixels by the mode and 2 × 2 by the camera.
          await double(shown, 600, 200)
          const [[a, b], [c, d]] = calibrationFor('20x', 0.1187).geometry.camera_to_stage as [
            [number, number],
            [number, number],
          ]
          expect(shown.world.moves).toHaveLength(1)
          const [move] = shown.world.moves
          expect(move!.dx).toBeCloseTo(a * 912 + b * -456, 6)
          expect(move!.dy).toBeCloseTo(c * 912 + d * -456, 6)
          expect(move!.dz).toBe(0)
          expect(shown.notices()).toEqual([])
        })

        it("on the histogram, over the frame, is the histogram's", async () => {
          const shown = await zooming(undefined, (world) => {
            world.objective = OBJECTIVES['20x']
            world.calibration = calibrationFor('20x', 0.1187)
          })
          await shown.live().get('[data-overlay-switch="histogram"]').trigger('click')
          await flushPromises()
          const button = () => shown.live().get('.histogram button')
          await double({ frame: button }, 100, 60)
          expect(shown.world.moves).toEqual([])
          // The same place, on the frame itself, moves.
          await double(shown, 100, 60)
          expect(shown.world.moves).toHaveLength(1)
        })

        it('off the frame moves nothing, and says nothing', async () => {
          const shown = await zooming(undefined, (world) => {
            world.objective = OBJECTIVES['20x']
            world.calibration = calibrationFor('20x', 0.1187)
          })
          await flushPromises()
          // The frame fitted leaves 33 CSS pixels above and below it.
          await double(shown, 400, 10)
          await double(shown, 400, 590)
          expect(shown.world.moves).toEqual([])
          expect(shown.notices()).toEqual([])
        })

        it('without a calibration for the objective fitted, says one is needed, and moves nothing', async () => {
          const shown = await zooming(undefined, (world) => {
            world.objective = OBJECTIVES['10x']
            world.calibration = calibrationFor('20x', 0.1187)
          })
          await flushPromises()
          await double(shown, 600, 200)
          expect(shown.world.moves).toEqual([])
          expect(shown.notices()).toEqual([['warning', 'calibrate first']])
        })

        it("refused, says why in the server's words", async () => {
          const shown = await zooming(undefined, (world) => {
            world.objective = OBJECTIVES['20x']
            world.calibration = calibrationFor('20x', 0.1187)
            world.refusingMove = 'the scan holds the stage'
          })
          await flushPromises()
          await double(shown, 600, 200)
          expect(shown.notices()).toEqual([['failure', 'the scan holds the stage']])
        })
      })
    })
  })
})
