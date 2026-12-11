// The live view (P4.05a): the stream asked for at the view's size in device pixels, and again as
// it changes; each frame drawn fitted, and its numbers; what it says when frames are late, not
// coming, or refused; resting while hidden or without an area; and stopping as it goes. Drawn
// with WebGL2 where it is given, again once a lost context is back; and Start and Stop as the
// camera's `streaming` says (P4.05a′).
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { createI18n } from 'vue-i18n'
import { cameraWorld } from '../../../test/camera'
import { bitmap, fakePreviews, header } from '../../../test/preview'
import { fakeGl } from '../../../test/webgl'
import { PREVIEWS } from '../../api/preview/client'
import type { FrameHeader } from '../../api/preview/header'
import { useNotices } from '../../ui/notices'
import LiveView from './LiveView.vue'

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
          sizeValue: '{width}×{height} q{quality}',
          lowered: '{width}×{height} q{quality} lowered',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

let observed: ((entries: unknown[]) => void) | undefined
let drawn: unknown[][] = []
/** Whether the canvas gives WebGL2; and the context it gave, by hand. */
let givesGl = false
let gl: ReturnType<typeof fakeGl> | undefined

beforeEach(() => {
  drawn = []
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
    return {
      canvas: this,
      clearRect: () => undefined,
      drawImage: (...args: unknown[]) => drawn.push(args.slice(1)),
      imageSmoothingQuality: 'low',
    } as unknown as CanvasRenderingContext2D
  } as never)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  vi.useRealTimers()
  Object.defineProperty(document, 'visibilityState', { value: 'visible', configurable: true })
})

/** The view, there while `here` is, over previews by hand and a camera that streams while
 * `streaming`, its socket not yet open. */
function view(streaming = true) {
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
        provide: { ...world.provide, [PREVIEWS as symbol]: previews },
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
    expect(worker().posted[0]).toMatchObject({ kind: 'open', state: { width: 16, height: 16 } })
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 1500.4, blockSize: 999.6 }] }])
    expect(worker().posted.at(-1)).toEqual({ kind: 'state', state: { width: 1500, height: 1000 } })
    vi.stubGlobal('devicePixelRatio', 2)
    observed!([{ contentRect: { width: 400, height: 5000 } }])
    expect(worker().posted.at(-1)).toEqual({ kind: 'state', state: { width: 800, height: 8192 } })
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
    expect(drawn).toEqual([[228, 0, 456, 304]])
    expect(worker().posted.at(-1)).toEqual({ kind: 'drawn', sequence: 4 })
    expect(live().get('.numbers').text()).toMatch(
      /^live\.rate0\.0 a secondlive\.server42 mslive\.page\d+ mslive\.size456×304 q80$/,
    )
    expect(live().attributes('data-sequence')).toBe('4')
    observed!([{ devicePixelContentBoxSize: [{ inlineSize: 456, blockSize: 608 }] }])
    expect(drawn.at(-1)).toEqual([0, 152, 456, 304])
    tells(5, { lowered: true, quality: 40 })
    await vi.waitFor(() => expect(live().text()).toContain('q40 lowered'))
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
    })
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
      { kind: 'open', url: fakePreviews().previews.url, state: { width: 640, height: 480 } },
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
})
