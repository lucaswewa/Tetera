// The live view (P4.05a): the stream asked for at the view's size in device pixels, and again as
// it changes; each frame drawn fitted, and its numbers; what it says when frames are late, not
// coming, or refused; resting while hidden or without an area; and stopping as it goes.
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { createI18n } from 'vue-i18n'
import { bitmap, fakePreviews, header } from '../../../test/preview'
import { PREVIEWS } from '../../api/preview/client'
import type { FrameHeader } from '../../api/preview/header'
import LiveView from './LiveView.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        live: {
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

beforeEach(() => {
  drawn = []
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
  ) {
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

/** The view, there while `here` is, over previews by hand. */
function view() {
  const { previews, last, workers } = fakePreviews()
  const here = ref(true)
  const wrapper = mount(
    defineComponent({
      setup: () => () => (here.value ? h(LiveView) : null),
    }),
    { global: { plugins: [strings()], provide: { [PREVIEWS as symbol]: previews } } },
  )
  const live = () => wrapper.get('.live')
  const tells = (sequence: number, more: Partial<FrameHeader> = {}) =>
    last().tell({
      kind: 'frame',
      header: header({ sequence, ...more }),
      bitmap: bitmap(),
      waited: 2,
    })
  return { wrapper, worker: last, workers, live, tells, here }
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

  it('stops as it goes: its socket closed, then its worker ended', async () => {
    const { worker, here, workers } = view()
    here.value = false
    await flushPromises()
    expect(worker().kinds().at(-1)).toBe('close')
    worker().tell({ kind: 'closed' })
    await flushPromises()
    expect(worker().terminated).toBe(true)
    expect(workers).toHaveLength(1)
  })
})
