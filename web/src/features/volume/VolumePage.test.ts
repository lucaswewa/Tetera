// A volume in 3D (P4.10c) over a server by hand, VTK.js's wrapper stubbed: its name, the way back
// and what was read, at the level that fits the stage; the scene opened in the stage on its
// background and the volume shown in it; seen through a preset and a ramp; a colour volume's own
// colours; turned and zoomed by the keys and the buttons; the theme followed; kept by the page, so
// a volume opened again isn't read again; a scene that can't be drawn, or a volume that can't be
// read, said; and, left, the read given up and the scene let go.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { artifactOf, datasetOf, galleryWorld } from '../../../test/gallery'
import { encoded, headerOf, META, samplesOf } from '../../../test/volume'
import type { VolumeMeta, Voxels } from '../../api/media'
import Button from '../../ui/Button.vue'
import Select from '../../ui/Select.vue'
import Slider from '../../ui/Slider.vue'
import { firstRamp, type Seen } from './presets'
import { kept } from './read'
import type { Rgb } from './render'
import VolumePage from './VolumePage.vue'

/** The wrapper by hand: each scene opened, and what each was asked. */
const stub = vi.hoisted(() => ({
  opened: [] as { container: HTMLElement; background: Rgb; calls: unknown[][] }[],
  /** Why opening fails, if it does: a browser without WebGL2. */
  fails: undefined as string | undefined,
}))
vi.mock('./render', () => ({
  openScene: (container: HTMLElement, background: Rgb) => {
    if (stub.fails !== undefined) throw new Error(stub.fails)
    const calls: unknown[][] = []
    stub.opened.push({ container, background, calls })
    const record =
      (name: string) =>
      (...args: unknown[]) =>
        void calls.push([name, ...args])
    return {
      show: (voxels: Voxels, seen: Seen) => calls.push(['show', voxels.header.level, { ...seen }]),
      see: (seen: Seen) => calls.push(['see', { ...seen }]),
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
          opening: 'Opening the volume',
          back: 'Back to {name}',
          backToIt: 'Back to the dataset',
          unread: "The volume couldn't be read: {why}",
          reading: 'Reading the volume…',
          failed: "It couldn't be drawn: {why}",
          label: '{name}, in 3D',
          facts: {
            size: 'Its size',
            drawn: 'Drawn at',
            voxel: 'A voxel',
            kept: 'Kept',
          },
          voxels: '{w} × {h} × {d} voxels',
          level: 'level {n}, {w} × {h} × {d}',
          um: '{x} × {y} × {z} µm',
          unknown: 'not known',
          keptOf: '{used} of {budget}',
          seen: 'How it is seen',
          preset: 'Colours',
          presets: { grey: 'Grey', hot: 'Hot', coolWarm: 'Cool to warm' },
          ownColours: 'Its own colours: the ramp is over how dark each voxel is.',
          clear: 'Clear up to',
          dense: 'Dense from',
          percent: '{percent} %',
          turn: 'Turn',
          left: 'Left',
          right: 'Right',
          up: 'Up',
          down: 'Down',
          nearer: 'Nearer',
          farther: 'Farther',
          reset: 'From in front',
          keys: 'Dragging, or the arrows, turn it; the wheel, or plus and minus, zoom; 0 shows it from in front.',
        },
      },
    },
  })
const dataset = datasetOf('liver', 'stack of 16')
/** How the stock volume is seen first, at level 1: its ramp from its own voxels. */
const { clear: firstClear, dense: firstDense } = firstRamp(samplesOf(META, 1), 1)
const FIRST: Seen = { preset: 'grey', clear: firstClear, dense: firstDense }

/** A server with `meta`'s volume, each brick the whole at the level its voxels hold, held until
 * let go if `holding`. */
function world(meta: VolumeMeta = META, { holding = false, heeds = false } = {}) {
  const made = galleryWorld('liver')
  made.world.datasets = [dataset]
  const artifact = artifactOf(dataset, 'the volume', 'volume')
  made.world.artifacts[dataset.id] = [{ ...artifact, info: { ...artifact.info, id: meta.id } }]
  const bricks: Request[] = []
  const metas: Request[] = []
  const held: (() => void)[] = []
  made.world.media = async (request) => {
    const url = new URL(request.url)
    if (url.pathname === `/api/v1/volume/${meta.id}/meta`) {
      metas.push(request)
      return new Response(JSON.stringify(meta), { headers: { 'content-type': 'application/json' } })
    }
    bricks.push(request)
    if (holding) {
      await new Promise<void>((go, stop) => {
        held.push(go)
        // As the browser's fetch does, if asked to.
        if (heeds) request.signal.addEventListener('abort', () => stop(new Error('given up')))
      })
    }
    const voxels = Number(url.searchParams.get('voxels'))
    const level = meta.levels.findIndex(({ size: [w, h, d] }) => w * h * d <= voxels)
    const samples =
      meta.channels === 3 ? new Uint8Array(samplesOf(meta, level).length) : samplesOf(meta, level)
    return new Response(encoded(headerOf(meta, level), samples))
  }
  return { ...made, bricks, metas, held }
}

/** The page at `what`, over `made`, its stage 40 × 30 CSS pixels: level 1 of the stock volume. */
async function page(made = world(), what = META.id, scheme = 'light') {
  const shown = mount(VolumePage, {
    props: { dataset: dataset.id, what, scheme },
    global: { plugins: [strings(), createPinia()], provide: made.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  made.fake.last('datasets').open()
  await flushPromises()
  const scene = () => stub.opened.at(-1)!
  const press = async (label: string) => {
    await shown
      .findAllComponents(Button)
      .find((b) => b.props('label') === label)!
      .trigger('click')
    await flushPromises()
  }
  const facts = () => shown.findAll('[data-fact]').map((f) => [f.attributes('data-fact'), f.text()])
  const alerts = () => shown.findAll('[role="alert"]').map((one) => one.text())
  return { ...made, shown, scene, press, facts, alerts }
}

beforeEach(() => {
  stub.opened = []
  stub.fails = undefined
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockReturnValue(
    DOMRect.fromRect({ width: 40, height: 30 }),
  )
  for (const {
    size: [w, h, d],
  } of META.levels) {
    for (const id of [META.id, 'colour']) kept.drop(`${id} ${w * h * d}`)
  }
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

describe('a volume in 3D', () => {
  it('reads it at the level that fits the stage, and shows it in a scene there', async () => {
    const { shown, scene, facts, alerts, bricks } = await page()
    expect(shown.get('h1').text()).toBe('the volume')
    const back = shown.get('a')
    expect([back.text(), back.attributes('href')]).toEqual([
      'Back to stack of 16',
      `#/gallery/${dataset.id}`,
    ])
    expect(new URL(bricks[0]!.url).search).toBe(`?voxels=${32 * 24 * 16}&raw=true`)
    const stage = shown.get('.stage')
    expect(scene().container).toBe(stage.element)
    // Shown once, its first ramp with it, and not told it again.
    expect(scene().calls).toEqual([['show', 1, FIRST]])
    expect(stage.attributes()).toMatchObject({
      role: 'img',
      'aria-label': 'the volume, in 3D',
      'aria-busy': 'false',
      tabindex: '0',
    })
    expect(shown.find('.reading').exists()).toBe(false)
    expect(facts()).toEqual([
      ['size', '64 × 48 × 16 voxels'],
      ['drawn', 'level 1, 32 × 24 × 16'],
      ['voxel', '1.00 × 1.00 × 2.00 µm'],
      ['kept', '24.0 KiB of 256 MiB'],
    ])
    expect(alerts()).toEqual([])
  })

  it('says it is reading until the volume has come', async () => {
    const made = world(META, { holding: true })
    const { shown, held, scene } = await page(made)
    expect(shown.get('.reading').text()).toBe('Reading the volume…')
    expect(shown.get('.stage').attributes('aria-busy')).toBe('true')
    expect(shown.find('.seen').exists()).toBe(false)
    held.forEach((go) => go())
    await flushPromises()
    expect(shown.find('.reading').exists()).toBe(false)
    expect(scene().calls[0]![0]).toBe('show')
  })

  it('draws it on the stage’s background, and follows the theme', async () => {
    const { shown, scene } = await page()
    expect(scene().background).toHaveLength(3)
    await shown.setProps({ scheme: 'dark' })
    await flushPromises()
    expect(scene().calls.at(-1)![0]).toBe('background')
  })

  it('is seen through the preset chosen and the ramp’s ends', async () => {
    const { shown, scene } = await page()
    const select = shown.getComponent(Select)
    expect(select.props('options')).toEqual([
      { value: 'grey', label: 'Grey' },
      { value: 'hot', label: 'Hot' },
      { value: 'coolWarm', label: 'Cool to warm' },
    ])
    select.vm.$emit('update:modelValue', 'hot')
    await flushPromises()
    expect(scene().calls.at(-1)).toEqual(['see', { ...FIRST, preset: 'hot' }])
    const [clear, dense] = shown.findAllComponents(Slider)
    expect(clear!.props('text')).toBe(`${Math.round(FIRST.clear * 100)} %`)
    clear!.vm.$emit('update:modelValue', 0.3)
    await flushPromises()
    expect(scene().calls.at(-1)).toEqual(['see', { preset: 'hot', clear: 0.3, dense: FIRST.dense }])
    dense!.vm.$emit('update:modelValue', 0.05)
    await flushPromises()
    expect(scene().calls.at(-1)).toEqual(['see', { preset: 'hot', clear: 0.3, dense: 0.05 }])
    expect(dense!.props('text')).toBe('5 %')
  })

  it('keeps a colour volume’s own colours, with no preset to choose', async () => {
    const colour: VolumeMeta = { ...META, id: 'colour', channels: 3, sample: 'u8' }
    const { shown } = await page(world(colour), 'colour')
    expect(shown.findComponent(Select).exists()).toBe(false)
    expect(shown.get('.seen .about').text()).toBe(
      'Its own colours: the ramp is over how dark each voxel is.',
    )
    expect(shown.findAllComponents(Slider)).toHaveLength(2)
  })

  it('is turned and zoomed by the keys, and shown from in front by 0', async () => {
    const { shown, scene } = await page()
    const stage = shown.get('.stage')
    const pressed: [string, boolean][] = []
    for (const [key, shiftKey] of [
      ['ArrowLeft', false],
      ['ArrowRight', false],
      ['ArrowUp', true],
      ['ArrowDown', false],
      ['+', false],
      ['=', false],
      ['-', false],
      ['0', false],
      ['a', false],
    ] as const) {
      const event = new KeyboardEvent('keydown', { key, shiftKey, cancelable: true })
      stage.element.dispatchEvent(event)
      pressed.push([key, event.defaultPrevented])
    }
    // A key with Control is the browser's.
    stage.element.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', ctrlKey: true }))
    expect(scene().calls.slice(1)).toEqual([
      ['turn', -10, 0],
      ['turn', 10, 0],
      ['turn', 0, 45],
      ['turn', 0, -10],
      ['zoom', 1.25],
      ['zoom', 1.25],
      ['zoom', 0.8],
      ['reset'],
    ])
    expect(pressed.filter(([, taken]) => !taken).map(([key]) => key)).toEqual(['a'])
  })

  it('is turned and zoomed by the pane’s buttons', async () => {
    const { press, scene, shown } = await page()
    for (const label of ['Left', 'Right', 'Up', 'Down', 'Nearer', 'Farther', 'From in front']) {
      await press(label)
    }
    expect(scene().calls.slice(1)).toEqual([
      ['turn', -10, 0],
      ['turn', 10, 0],
      ['turn', 0, 10],
      ['turn', 0, -10],
      ['zoom', 1.25],
      ['zoom', 0.8],
      ['reset'],
    ])
    expect(shown.get('[role="group"]').attributes('aria-label')).toBe('Turn')
  })

  it('is kept by the page, so a volume opened again is not read again', async () => {
    const first = await page()
    expect(first.bricks).toHaveLength(1)
    first.shown.unmount()
    const again = await page(world())
    expect(again.bricks).toHaveLength(0)
    expect(again.scene().calls).toEqual([['show', 1, FIRST]])
    expect(again.facts().at(-1)).toEqual(['kept', '24.0 KiB of 256 MiB'])
  })

  it('says why it could not be drawn, and tries again as the stage changes size', async () => {
    const observed: ResizeObserverCallback[] = []
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(told: ResizeObserverCallback) {
          observed.push(told)
        }
        observe() {}
        disconnect() {}
      },
    )
    stub.fails = 'no WebGL2'
    const { alerts, shown, scene } = await page()
    expect(alerts()).toEqual(["It couldn't be drawn: no WebGL2"])
    expect(shown.find('.reading').exists()).toBe(false)
    expect(shown.get('.stage').attributes('aria-busy')).toBe('false')
    stub.fails = undefined
    observed[0]!([], {} as ResizeObserver)
    await flushPromises()
    expect(alerts()).toEqual([])
    expect(scene().calls).toEqual([['show', 1, FIRST]])
    vi.unstubAllGlobals()
  })

  it('shows a read given up for a newer one never, nor says it failed', async () => {
    const observed: ResizeObserverCallback[] = []
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(told: ResizeObserverCallback) {
          observed.push(told)
        }
        observe() {}
        disconnect() {}
      },
    )
    // Level 1 asked for, then the stage grown before it comes: level 0 asked for, level 1 given up.
    const made = world(META, { holding: true })
    const { held, bricks, scene, alerts } = await page(made)
    held[0]!()
    await flushPromises()
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(
      DOMRect.fromRect({ width: 64, height: 50 }),
    )
    observed[0]!([], {} as ResizeObserver)
    await flushPromises()
    const more = (width: number) =>
      vi
        .mocked(HTMLElement.prototype.getBoundingClientRect)
        .mockReturnValue(DOMRect.fromRect({ width, height: 10 }))
    // Shown at level 1, then grown to 64 and shrunk again to 40 while level 0 is read: level 0's
    // read given up, and level 1 kept by the page shown.
    more(40)
    observed[0]!([], {} as ResizeObserver)
    await flushPromises()
    expect(bricks.map((r) => new URL(r.url).searchParams.get('voxels'))).toEqual([
      String(32 * 24 * 16),
      String(64 * 48 * 16),
    ])
    expect(bricks[1]!.signal.aborted).toBe(true)
    held[1]!()
    await flushPromises()
    expect(scene().calls.filter(([what]) => what === 'show')).toEqual([
      ['show', 1, FIRST],
      ['show', 1, FIRST],
    ])
    expect(alerts()).toEqual([])
    vi.unstubAllGlobals()
  })

  it('says nothing failed when a read given up fails as it is given up', async () => {
    const observed: ResizeObserverCallback[] = []
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(told: ResizeObserverCallback) {
          observed.push(told)
        }
        observe() {}
        disconnect() {}
      },
    )
    const made = world(META, { holding: true, heeds: true })
    const { held, scene, alerts } = await page(made)
    held[0]!()
    await flushPromises()
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(
      DOMRect.fromRect({ width: 64, height: 50 }),
    )
    observed[0]!([], {} as ResizeObserver)
    await flushPromises()
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(
      DOMRect.fromRect({ width: 40, height: 30 }),
    )
    observed[0]!([], {} as ResizeObserver)
    await flushPromises()
    expect(alerts()).toEqual([])
    expect(scene().calls.filter(([what]) => what === 'show')).toHaveLength(2)
    vi.unstubAllGlobals()
  })

  it('fits the level to the stage’s longer side, across or down', async () => {
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(
      DOMRect.fromRect({ width: 20, height: 40 }),
    )
    const { facts } = await page()
    expect(facts()[1]).toEqual(['drawn', 'level 1, 32 × 24 × 16'])
  })

  it('says a voxel’s size isn’t known when any of its sides isn’t', async () => {
    const flat: VolumeMeta = { ...META, z_step_um: null }
    const { facts } = await page(world(flat))
    expect(facts()[2]).toEqual(['voxel', 'not known'])
  })

  it('reads the volume again as its dataset changes, but draws it again only if it is another', async () => {
    const made = world()
    const { tell, metas, scene } = await page(made)
    expect(metas).toHaveLength(1)
    // Another dataset's change: nothing read.
    tell('renamed', datasetOf('liver', 'other'))
    await flushPromises()
    expect(metas).toHaveLength(1)
    // Its own: read again, the same volume, not drawn again.
    tell('renamed', dataset)
    await flushPromises()
    expect(metas).toHaveLength(2)
    expect(scene().calls).toEqual([['show', 1, FIRST]])
  })

  it('says why the volume could not be read', async () => {
    const made = world()
    made.world.media = () => new Response('no volume "stack"', { status: 404 })
    const { alerts, shown } = await page(made)
    expect(alerts()).toEqual(['The volume couldn\'t be read: no volume "stack"'])
    expect(shown.get('h1').text()).toBe('Opening the volume')
    expect(stub.opened).toEqual([])
  })

  it('fits the scene to the stage as it changes size, read again if another level fits', async () => {
    const observed: ResizeObserverCallback[] = []
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(told: ResizeObserverCallback) {
          observed.push(told)
        }
        observe() {}
        disconnect() {}
      },
    )
    const { scene, shown, bricks, facts } = await page()
    // A stage of 40 still: the level read fits it.
    observed[0]!([], {} as ResizeObserver)
    await flushPromises()
    expect(scene().calls.at(-1)).toEqual(['resize'])
    expect(bricks).toHaveLength(1)
    // The ramp moved, then the stage grown to 64: level 0, read and shown in the same scene, the
    // ramp as it was set.
    shown.getComponent(Slider).vm.$emit('update:modelValue', 0.3)
    await flushPromises()
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockReturnValue(
      DOMRect.fromRect({ width: 64, height: 50 }),
    )
    observed[0]!([], {} as ResizeObserver)
    await flushPromises()
    expect(new URL(bricks[1]!.url).search).toBe(`?voxels=${64 * 48 * 16}&raw=true`)
    expect(stub.opened).toHaveLength(1)
    expect(scene().calls.at(-1)).toEqual(['show', 0, { ...FIRST, clear: 0.3 }])
    expect(facts()[1]).toEqual(['drawn', 'level 0, 64 × 48 × 16'])
    vi.unstubAllGlobals()
  })

  it('left, gives up its read, and lets go of the scene', async () => {
    const made = world(META, { holding: true })
    const { shown, bricks, held } = await page(made)
    // Its scene opened as the volume was read.
    expect(stub.opened).toHaveLength(1)
    shown.unmount()
    expect(bricks[0]!.signal.aborted).toBe(true)
    // The volume come after all: not shown, and the scene let go.
    held.forEach((go) => go())
    await flushPromises()
    expect(stub.opened[0]!.calls).toEqual([['close']])
    // Left once drawn, the scene is let go.
    const drawn = await page(world())
    drawn.shown.unmount()
    expect(drawn.scene().calls.at(-1)).toEqual(['close'])
  })
})
