// A depth map as a surface (P4.10c″) over a server by hand, its VTK.js wrapper stubbed: its name
// and the way back; the map read whole, as its own samples, through the volume routes; its mesh
// built and shown on the stage's background, exaggerated at first so its heights' range is a
// quarter of its narrower side; its facts; its image painted below it through the same colours,
// its gaps clear; another preset and another exaggeration; turned and zoomed by the keys and the
// buttons; the theme followed; a map that can't be read, or a surface that can't be drawn, said;
// and, left, the read given up and the surface let go. Without WebGL2, the image alone, and why.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { artifactOf, datasetOf, galleryWorld } from '../../../test/gallery'
import { encoded, headerOf } from '../../../test/volume'
import type { VolumeMeta } from '../../api/media'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import Select from '../../ui/Select.vue'
import Slider from '../../ui/Slider.vue'
import type { Preset } from './presets'
import { kept } from './read'
import type { Rgb } from './render'
import { profileOf } from './profile'
import ProfileChart from './ProfileChart.vue'
import { mapPixelsOf, type Mesh } from './surface'
import SurfacePage from './SurfacePage.vue'

/** The wrapper by hand: each surface opened, and what each was asked. */
const stub = vi.hoisted(() => ({
  opened: [] as { container: HTMLElement; background: Rgb; calls: unknown[][] }[],
  /** Why opening fails, if it does. */
  fails: undefined as string | undefined,
  /** Whether the browser has WebGL2, as the page asks. */
  webgl: true,
}))
vi.mock('./slices', async (actual) => ({
  ...(await actual<typeof import('./slices')>()),
  hasWebgl2: () => stub.webgl,
}))
vi.mock('./relief', () => ({
  openRelief: (container: HTMLElement, background: Rgb) => {
    if (stub.fails !== undefined) throw new Error(stub.fails)
    const calls: unknown[][] = []
    stub.opened.push({ container, background, calls })
    const record =
      (name: string) =>
      (...args: unknown[]) =>
        void calls.push([name, ...args])
    return {
      show: (mesh: Mesh, range: [number, number], preset: Preset) =>
        calls.push(['show', mesh, range, preset]),
      see: record('see'),
      exaggerate: record('exaggerate'),
      turn: record('turn'),
      zoom: record('zoom'),
      reset: record('reset'),
      background: record('background'),
      resize: record('resize'),
      close: record('close'),
    }
  },
}))

/** The pages mounted, to unmount after each test. */
let mounted: { unmount: () => void }[] = []

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        volume: {
          back: 'Back to {name}',
          backToIt: 'Back to the dataset',
          failed: "It couldn't be drawn: {why}",
          unknown: 'not known',
          seen: 'How it is seen',
          preset: 'Colours',
          presets: { grey: 'Grey', hot: 'Hot', coolWarm: 'Cool to warm' },
          turn: 'Turn',
          left: 'Left',
          right: 'Right',
          up: 'Up',
          down: 'Down',
          nearer: 'Nearer',
          farther: 'Farther',
        },
        surface: {
          opening: 'Opening the depth map',
          unread: "The depth map couldn't be read: {why}",
          reading: 'Reading the depth map…',
          label: '{name}, as a surface',
          image: '{name}, as an image',
          imageOf: 'The map in the same colours, its gaps clear.',
          noWebgl: 'No WebGL2: the map alone.',
          facts: {
            size: 'Its size',
            pixel: 'A pixel',
            heights: 'Its heights',
            gaps: 'Gaps',
            mesh: 'Drawn with',
          },
          pixels: '{w} × {h} pixels',
          um: '{um} µm',
          heights: '{lo} to {hi} µm',
          gapsOf: '{n} pixels, {percent} %',
          meshOf: 'a point every {stride} pixels, {squares} squares',
          exaggeration: 'Heights exaggerated',
          times: '× {n}',
          reset: 'From above',
          keys: 'The keys.',
          profile: {
            title: 'Its profile',
            keys: 'Drag a line.',
            line: 'The line from ({x0}, {y0}) to ({x1}, {y1})',
            along: 'Along the profile',
            unchosen: '{n} samples',
            at: '{along} along, at ({x}, {y}): {height}',
            gap: 'a gap',
            pixels: '{n} pixels',
            alongUm: 'Along, µm',
            alongPixels: 'Along, pixels',
            height: 'Height, µm',
            ends: 'From {first} to {last}: a rise of {rise}.',
            none: 'Gaps alone.',
            table: 'Its {n} samples',
          },
        },
      },
    },
  })
const dataset = datasetOf('liver', 'stack of 21')

/** A depth map of 8 × 5 pixels, 2 µm each: heights 1,000 to 1,003.9 µm, a gap at (3, 2). */
const MAP: VolumeMeta = {
  id: 'depth',
  channels: 1,
  sample: 'f32',
  pixel_size_um: 2,
  z_step_um: null,
  levels: [{ size: [8, 5, 1], scale: [1, 1, 1] }],
}
const HEIGHTS = Float32Array.from({ length: 40 }, (_, i) => (i === 19 ? NaN : 1000 + i * 0.1))

/** A server with `map`, its heights `heights`, and maps of the same heights named `others`: each
 * brick held until let go if `holding`, given up as it is asked to unless `stubborn`; that of
 * each of `broken` failing; or none, if `missing`. */
function world({
  holding = false,
  stubborn = false,
  missing = false,
  map = MAP,
  heights = HEIGHTS,
  others = [] as string[],
  broken = [] as string[],
} = {}) {
  const made = galleryWorld('liver')
  made.world.datasets = [dataset]
  const [width, height] = map.levels[0]!.size
  const about = { width, height, channels: 1, sample: 'f32', pixel_size_um: map.pixel_size_um }
  const artifact = artifactOf(dataset, 'depth', 'image', { about })
  made.world.artifacts[dataset.id] = [map.id, ...others].map((id, k) => ({
    ...artifact,
    info: { ...artifact.info, id, name: k === 0 ? 'depth' : id },
  }))
  const bricks: Request[] = []
  const held: (() => void)[] = []
  made.world.media = async (request) => {
    const [id, route] = new URL(request.url).pathname.split('/').slice(4)
    const one = { ...map, id: id! }
    if (route === 'meta') {
      if (missing) return new Response('artifact depth is an image of 3 channels', { status: 404 })
      return new Response(JSON.stringify(one), { headers: { 'content-type': 'application/json' } })
    }
    bricks.push(request)
    if (holding) {
      await new Promise<void>((go, stop) => {
        held.push(go)
        if (!stubborn) request.signal.addEventListener('abort', () => stop(new Error('given up')))
      })
    }
    if (broken.includes(id!)) return new Response('the store is gone', { status: 500 })
    return new Response(encoded(headerOf(one, 0), heights))
  }
  return { ...made, bricks, held }
}

/** What each canvas was last painted with. */
let painted = new Map<HTMLCanvasElement, Uint8ClampedArray>()

/** Paints `canvas` with an image of its size. */
const put = (canvas: HTMLCanvasElement) => (image: ImageData) => {
  expect([canvas.width, canvas.height]).toEqual([image.width, image.height])
  painted.set(canvas, image.data.slice())
}

/** The page over `made`, at map `what`. */
async function page(made = world(), scheme = 'light', what = MAP.id) {
  const shown = mount(SurfacePage, {
    props: { dataset: dataset.id, what, scheme },
    global: { plugins: [strings(), createPinia()], provide: made.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  made.fake.last('datasets').open()
  await flushPromises()
  const relief = () => stub.opened.at(-1)!
  const press = async (label: string) => {
    await shown
      .findAllComponents(Button)
      .find((b) => b.props('label') === label)!
      .trigger('click')
    await flushPromises()
  }
  const facts = () => shown.findAll('[data-fact]').map((f) => [f.attributes('data-fact'), f.text()])
  const alerts = () => shown.findAll('[role="alert"]').map((one) => one.text())
  const field = (label: string) =>
    shown.findAllComponents(Field).find((one) => one.props('label') === label)
  const image = () => shown.get('.map canvas').element as HTMLCanvasElement
  return { ...made, shown, relief, press, facts, alerts, field, image }
}

beforeEach(() => {
  stub.opened = []
  stub.fails = undefined
  stub.webgl = true
  painted = new Map()
  kept.drop(`${MAP.id} 40`)
  kept.drop('other 40')
  kept.drop('spiky 200')
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (
    this: HTMLCanvasElement,
    kind: string,
  ) {
    if (kind !== '2d') return null
    return {
      createImageData: (width: number, height: number) => ({
        width,
        height,
        data: new Uint8ClampedArray(width * height * 4),
      }),
      putImageData: put(this),
    }
  } as unknown as typeof HTMLCanvasElement.prototype.getContext)
})
afterEach(() => {
  for (const one of mounted) {
    try {
      one.unmount()
    } catch {
      // Unmounted by its test already.
    }
  }
  mounted = []
  vi.restoreAllMocks()
})

describe('a depth map as a surface', () => {
  it('reads the map whole, as its own samples, and shows its mesh on the stage', async () => {
    const { shown, relief, bricks, alerts } = await page()
    expect(shown.get('h1').text()).toBe('depth')
    const back = shown.get('a')
    expect([back.text(), back.attributes('href')]).toEqual([
      'Back to stack of 21',
      `#/gallery/${dataset.id}`,
    ])
    expect(new URL(bricks[0]!.url).search).toBe('?voxels=40&raw=true')
    const stage = shown.get('.stage')
    expect(relief().container).toBe(stage.element)
    expect(relief().background).toHaveLength(3)
    // Exaggerated first, so that it is drawn so: 10 µm / 4 / 3.9 µm is 0.64, and never under 1.
    const [exaggerate, show] = relief().calls
    expect(exaggerate).toEqual(['exaggerate', 1])
    const [name, mesh, range, preset] = show as [string, Mesh, [number, number], Preset]
    expect([name, preset]).toEqual(['show', 'coolWarm'])
    expect(range[0]).toBeCloseTo(1000)
    expect(range[1]).toBeCloseTo(1003.9)
    // Its points 2 µm apart, its heights the map's; the four squares about the gap left out.
    expect([...mesh.points.subarray(0, 6)]).toEqual([0, 0, HEIGHTS[0], 2, 0, HEIGHTS[1]])
    expect([...mesh.points.subarray(39 * 3)]).toEqual([14, 8, HEIGHTS[39]])
    expect(mesh).toMatchObject({ squares: 7 * 4 - 4, gaps: 4, stride: 1 })
    expect(stage.attributes()).toMatchObject({
      role: 'img',
      'aria-label': 'depth, as a surface',
      'aria-busy': 'false',
      tabindex: '0',
    })
    expect(shown.find('.reading').exists()).toBe(false)
    expect(alerts()).toEqual([])
  })

  it('exaggerates the heights of a flat map so their range is a quarter of its narrower side', async () => {
    const made = world()
    // Heights over 0.039 µm: 10 µm / 4 / 0.039 µm is 64.1.
    HEIGHTS.forEach((h, i) => (HEIGHTS[i] = Number.isNaN(h) ? h : 1000 + i * 0.001))
    try {
      const { relief, field } = await page(made)
      expect(relief().calls[0]).toEqual(['exaggerate', 64])
      expect(field('Heights exaggerated')!.getComponent(Slider).props()).toMatchObject({
        modelValue: 64,
        min: 1,
        max: 100,
        step: 1,
        text: '× 64',
      })
    } finally {
      HEIGHTS.forEach((h, i) => (HEIGHTS[i] = Number.isNaN(h) ? h : 1000 + i * 0.1))
    }
  })

  it('is coloured, and exaggerated, over where its heights mostly lie', async () => {
    // 20 × 10 pixels, 1 µm each, rising from 0 to 0.199 µm; but for two spikes, far up and down.
    const spiky: VolumeMeta = {
      ...MAP,
      id: 'spiky',
      pixel_size_um: 1,
      levels: [{ size: [20, 10, 1], scale: [1, 1, 1] }],
    }
    const heights = Float32Array.from({ length: 200 }, (_, i) => i / 1000)
    heights[50] = -500
    heights[150] = 900
    const { relief, facts, image } = await page(world({ map: spiky, heights }), 'light', 'spiky')
    // Its heights at 1 and at 198: the 3rd and the 198th of the 200 in order, the spikes left out.
    const spread = [heights[1]!, heights[198]!]
    const [exaggerate, show] = relief().calls
    expect((show as unknown[])[2]).toEqual(spread)
    // 10 µm / 4 / 0.197 µm, 12.7, rounded: over all of them, it would be 1.
    expect(exaggerate).toEqual(['exaggerate', 13])
    expect(painted.get(image())).toEqual(
      mapPixelsOf(heights, [20, 10], spread as [number, number], 'coolWarm'),
    )
    // The facts say all of them.
    expect(facts().find(([name]) => name === 'heights')).toEqual(['heights', '-500 to 900 µm'])
  })

  it('says its size, its pixel, its heights, its gaps and its mesh', async () => {
    const { facts } = await page()
    expect(facts()).toEqual([
      ['size', '8 × 5 pixels'],
      ['pixel', '2 µm'],
      ['heights', '1000 to 1003.9 µm'],
      ['gaps', '1 pixels, 2.5 %'],
      ['mesh', 'a point every 1 pixels, 24 squares'],
    ])
    // A pixel of no size isn't known.
    const none = await page(world({ map: { ...MAP, pixel_size_um: 0 } }))
    expect(none.facts()[1]).toEqual(['pixel', 'not known'])
  })

  it('paints the map below it through the same colours, its gaps clear', async () => {
    const { image, shown } = await page()
    const canvas = image()
    expect([canvas.width, canvas.height]).toEqual([8, 5])
    const range = [1000, 1000 + 3.9] as const
    const [lo, hi] = [Math.fround(range[0]), Math.fround(1000 + 39 * 0.1)]
    expect(painted.get(canvas)).toEqual(mapPixelsOf(HEIGHTS, [8, 5], [lo, hi], 'coolWarm'))
    expect(painted.get(canvas)![19 * 4 + 3]).toBe(0)
    expect(shown.get('.map canvas').attributes()).toMatchObject({
      role: 'img',
      'aria-label': 'depth, as an image',
      'data-drawn': 'depth',
    })
    expect(shown.get('figcaption').text()).toBe(
      'The map in the same colours, its gaps clear. Drag a line.',
    )
  })

  it('is coloured by the preset chosen, the image too, and exaggerated as the slider says', async () => {
    const { shown, relief, image } = await page()
    const select = shown.getComponent(Select)
    expect(select.props('options')).toEqual([
      { value: 'grey', label: 'Grey' },
      { value: 'hot', label: 'Hot' },
      { value: 'coolWarm', label: 'Cool to warm' },
    ])
    select.vm.$emit('update:modelValue', 'grey')
    await flushPromises()
    expect(relief().calls.at(-1)).toEqual(['see', 'grey'])
    // The first pixel the lowest, black; the last the highest, white.
    const pixels = painted.get(image())!
    expect([...pixels.subarray(0, 4)]).toEqual([0, 0, 0, 255])
    expect([...pixels.subarray(39 * 4)]).toEqual([255, 255, 255, 255])
    const slider = shown.getComponent(Slider)
    slider.vm.$emit('update:modelValue', 40)
    await flushPromises()
    expect(relief().calls.at(-1)).toEqual(['exaggerate', 40])
    expect(slider.props('text')).toBe('× 40')
  })

  it('is turned and zoomed by the keys and the buttons, and shown from above by 0', async () => {
    const { shown, relief, press } = await page()
    const stage = shown.get('.stage')
    relief().calls.length = 0
    for (const [key, shiftKey] of [
      ['ArrowLeft', false],
      ['ArrowUp', true],
      ['-', false],
      ['0', false],
      ['x', false],
    ] as const) {
      await stage.trigger('keydown', { key, shiftKey })
    }
    expect(relief().calls).toEqual([['turn', -10, 0], ['turn', 0, 45], ['zoom', 0.8], ['reset']])
    relief().calls.length = 0
    for (const label of ['Right', 'Down', 'Nearer', 'From above']) await press(label)
    expect(relief().calls).toEqual([['turn', 10, 0], ['turn', 0, -10], ['zoom', 1.25], ['reset']])
    expect(shown.text()).toContain('The keys.')
  })

  it('follows the theme, and fits the surface to the stage as it changes size', async () => {
    const observed: ResizeObserverCallback[] = []
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(callback: ResizeObserverCallback) {
          observed.push(callback)
        }
        observe() {}
        disconnect() {}
      },
    )
    try {
      const { shown, relief } = await page()
      await shown.setProps({ scheme: 'dark' })
      await flushPromises()
      expect(relief().calls.at(-1)![0]).toBe('background')
      observed[0]!([], {} as ResizeObserver)
      expect(relief().calls.at(-1)).toEqual(['resize'])
    } finally {
      vi.unstubAllGlobals()
    }
  })

  it('says it is reading until the map has come, and gives the read up when it is left', async () => {
    const made = world({ holding: true })
    const { shown, held, bricks } = await page(made)
    expect(shown.get('.reading').text()).toBe('Reading the depth map…')
    expect(shown.get('.stage').attributes('aria-busy')).toBe('true')
    expect(shown.findComponent(Select).exists()).toBe(false)
    shown.unmount()
    await flushPromises()
    expect(bricks[0]!.signal.aborted).toBe(true)
    held.forEach((go) => go())
    await flushPromises()
    expect(stub.opened).toEqual([])
  })

  it('draws the map asked for last, the one given up neither drawn nor its failure said', async () => {
    // Given up as it is asked to: its failure isn't said.
    const made = world({ holding: true, others: ['other'] })
    const { shown, held, alerts, image } = await page(made)
    await shown.setProps({ what: 'other' })
    await flushPromises()
    expect(made.bricks.map(({ signal }) => signal.aborted)).toEqual([true, false])
    expect(alerts()).toEqual([])
    held.at(-1)!()
    await flushPromises()
    expect(image().getAttribute('data-drawn')).toBe('other')
    // Read all the same: it isn't drawn. The other read afresh, not as kept.
    kept.drop('other 40')
    const opened = stub.opened.length
    const late = world({ holding: true, stubborn: true, others: ['other'] })
    const second = await page(late)
    await second.shown.setProps({ what: 'other' })
    await flushPromises()
    late.held[0]!()
    await flushPromises()
    expect(second.image().getAttribute('data-drawn')).toBeNull()
    expect(stub.opened).toHaveLength(opened)
    late.held[1]!()
    await flushPromises()
    expect(second.image().getAttribute('data-drawn')).toBe('other')
  })

  it('says a failure until a map is drawn, and doesn’t draw one again as it is read again', async () => {
    const made = world({ others: ['other'], broken: [MAP.id] })
    const { shown, alerts, relief, image, tell } = await page(made)
    expect(alerts()).toEqual(["It couldn't be drawn: the store is gone"])
    await shown.setProps({ what: 'other' })
    await flushPromises()
    expect(alerts()).toEqual([])
    expect(image().getAttribute('data-drawn')).toBe('other')
    // The dataset changed, the map read again: the same map, not drawn again.
    const before = relief().calls.length
    tell('files', dataset)
    await flushPromises()
    expect(made.bricks).toHaveLength(2)
    expect(relief().calls).toHaveLength(before)
  })

  it('lets the surface go when it is left', async () => {
    const { shown, relief } = await page()
    shown.unmount()
    expect(relief().calls.at(-1)).toEqual(['close'])
  })

  it('says why a map couldn’t be read, or a surface drawn', async () => {
    const { alerts } = await page(world({ missing: true }))
    expect(alerts()).toEqual([
      "The depth map couldn't be read: artifact depth is an image of 3 channels",
    ])
    stub.fails = 'no WebGL context'
    const second = await page()
    expect(second.alerts()).toEqual(["It couldn't be drawn: no WebGL context"])
    expect(second.shown.find('.reading').exists()).toBe(false)
    // Its image is painted all the same.
    expect(painted.get(second.image())).toBeDefined()
  })

  it('charts the map’s profile across its middle to begin with, beside the map', async () => {
    const { shown } = await page()
    // The middle row, y 2, with the gap at (3, 2).
    expect(shown.get('[data-line]').attributes('data-line')).toBe('0,2 7,2')
    expect(shown.get('.drawn').attributes('aria-label')).toBe('The line from (0, 2) to (7, 2)')
    const chart = shown.getComponent(ProfileChart)
    expect(chart.props('profile')).toEqual(
      profileOf(HEIGHTS, [8, 5], [2, 2], { from: [0, 2], to: [7, 2] }),
    )
    expect(chart.props('profile').samples[3]!.height).toBeNaN()
    expect(chart.props('known')).toBe(true)
    expect(shown.get('[data-line] line').attributes()).toMatchObject({
      x1: '0.5',
      y1: '2.5',
      x2: '7.5',
      y2: '2.5',
    })
    expect(shown.find('[data-line] .marked').exists()).toBe(false)
  })

  it('draws the line by the pointer over the map, as large as its place holds it', async () => {
    const { shown } = await page()
    const drawn = shown.get('.drawn')
    // 8 × 5 pixels in a box 160 × 50 at (10, 20): 10 px a pixel, as its height allows.
    drawn.element.getBoundingClientRect = () =>
      ({ left: 10, top: 20, width: 160, height: 50 }) as DOMRect
    const line = () => shown.get('[data-line]').attributes('data-line')
    shown.getComponent(ProfileChart).vm.$emit('update:chosen', 4)
    await flushPromises()
    await drawn.trigger('pointerdown', { clientX: 25, clientY: 25, pointerId: 1 })
    expect(line()).toBe('1,0 1,0')
    // Begun afresh: nothing chosen along it.
    expect(shown.getComponent(ProfileChart).props('chosen')).toBeUndefined()
    await drawn.trigger('pointermove', { clientX: 79, clientY: 69, pointerId: 1 })
    expect(line()).toBe('1,0 6,4')
    // Past the map, to its edge.
    await drawn.trigger('pointermove', { clientX: 500, clientY: 500, pointerId: 1 })
    expect(line()).toBe('1,0 7,4')
    await drawn.trigger('pointerup', { pointerId: 1 })
    await drawn.trigger('pointermove', { clientX: 15, clientY: 25, pointerId: 1 })
    expect(line()).toBe('1,0 7,4')
    expect(shown.getComponent(ProfileChart).props('profile').samples).toHaveLength(7)
    // A pointer let go of elsewhere ends it too.
    await drawn.trigger('pointerdown', { clientX: 15, clientY: 25, pointerId: 2 })
    await drawn.trigger('pointercancel', { pointerId: 2 })
    await drawn.trigger('pointermove', { clientX: 79, clientY: 69, pointerId: 2 })
    expect(line()).toBe('0,0 0,0')
    // A map of no size on the page takes no line.
    drawn.element.getBoundingClientRect = () =>
      ({ left: 0, top: 0, width: 0, height: 0 }) as DOMRect
    await drawn.trigger('pointerdown', { clientX: 79, clientY: 69, pointerId: 3 })
    expect(line()).toBe('0,0 0,0')
  })

  it('moves the line by the arrows, ten pixels with Shift, within the map', async () => {
    const { shown } = await page()
    const drawn = shown.get('.drawn')
    const press = async (key: string, shiftKey = false) => {
      const event = new KeyboardEvent('keydown', { key, shiftKey, cancelable: true })
      drawn.element.dispatchEvent(event)
      await flushPromises()
      return event.defaultPrevented
    }
    const line = () => shown.get('[data-line]').attributes('data-line')
    expect(await press('ArrowDown')).toBe(true)
    expect(line()).toBe('0,3 7,3')
    await press('ArrowUp', true)
    expect(line()).toBe('0,0 7,0')
    // No room across.
    await press('ArrowLeft')
    await press('ArrowRight', true)
    expect(line()).toBe('0,0 7,0')
    expect(await press('a')).toBe(false)
    expect(shown.get('.drawn').attributes('aria-label')).toBe('The line from (0, 0) to (7, 0)')
  })

  it('marks the sample chosen on the map, and starts afresh on another map', async () => {
    const { shown } = await page(world({ others: ['other'] }))
    shown.getComponent(ProfileChart).vm.$emit('update:chosen', 5)
    await flushPromises()
    expect(
      shown.findAll('[data-line] .marked').map((m) => [m.attributes('x1'), m.attributes('y2')]),
    ).toEqual([
      ['5.5', '2.5'],
      ['5.5', '2.5'],
    ])
    await shown.get('.drawn').trigger('keydown', { key: 'ArrowUp' })
    await shown.setProps({ what: 'other' })
    await flushPromises()
    expect(shown.get('[data-line]').attributes('data-line')).toBe('0,2 7,2')
    expect(shown.getComponent(ProfileChart).props('chosen')).toBeUndefined()
    expect(shown.find('[data-line] .marked').exists()).toBe(false)
  })

  it('measures the profile in pixels where a pixel’s size isn’t known', async () => {
    const { shown } = await page(world({ map: { ...MAP, pixel_size_um: null } }))
    expect(shown.getComponent(ProfileChart).props('known')).toBe(false)
    expect(shown.getComponent(ProfileChart).props('profile').length).toBe(7)
    // Nor of no size.
    const none = await page(world({ map: { ...MAP, pixel_size_um: 0 } }))
    expect(none.shown.getComponent(ProfileChart).props('known')).toBe(false)
  })

  it('shows the image alone without WebGL2, and why', async () => {
    stub.webgl = false
    const { shown, facts, image, alerts } = await page()
    expect(shown.find('.stage').exists()).toBe(false)
    // Nothing drawn, nor tried: no failure to say.
    expect(alerts()).toEqual([])
    expect(shown.get('.views').classes()).toContain('flat')
    expect(shown.get('[role="note"]').text()).toBe('No WebGL2: the map alone.')
    expect(stub.opened).toEqual([])
    expect(painted.get(image())).toBeDefined()
    // No mesh, and nothing to turn or exaggerate.
    expect(facts().map(([name]) => name)).toEqual(['size', 'pixel', 'heights', 'gaps'])
    expect(shown.findComponent(Slider).exists()).toBe(false)
    expect(shown.findAllComponents(Button)).toEqual([])
    // Its profile still charted.
    expect(shown.getComponent(ProfileChart).props('profile').samples).toHaveLength(8)
  })
})
