// The viewer's page (P4.08b′) over a server by hand, its picture stubbed: the frame asked for and
// the frames either side of it to read ahead; gone through by the slider, the buttons and Page Up
// and Page Down; a frame that isn't, or a dataset that can't be read, said; the cursor in µm, or in
// pixels when a pixel's size isn't known; the scale bar as the picture is brought nearer; and kept
// current as the dataset changes. And what the page that holds it gives (P4.10a′): what lies over a
// frame, given the picture's place, its size and a way to zoom; what more is in the pane, given a
// pixel's size; and the picture's keys, before it acts on them.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, type Component, type FunctionalComponent, type PropType } from 'vue'
import { createI18n } from 'vue-i18n'
import { createMemoryHistory, createRouter, RouterView } from 'vue-router'
import {
  artifactOf,
  datasetOf,
  detailsOf,
  frameOf,
  galleryWorld,
  resultOf,
} from '../../../test/gallery'
import type { Picture } from '../../api/media'
import Button from '../../ui/Button.vue'
import type { Layer, View } from './deepZoom'
import ViewerPage from './ViewerPage.vue'

/** What the picture's stub was last given, and what its slot is drawn with. */
const stub = vi.hoisted(() => ({
  view: undefined as View | undefined,
  zoomAt: (() => undefined) as (by: number, x: number, y: number) => void,
  nearer: (() => undefined) as () => void,
  farther: (() => undefined) as () => void,
  whole: (() => undefined) as () => void,
  look: (() => undefined) as (box: object) => void,
}))
vi.mock('./DeepZoom.vue', () => ({
  default: defineComponent({
    name: 'DeepZoom',
    props: {
      label: { type: String, required: true },
      base: { type: Object as PropType<Layer>, required: true },
      layers: { type: Array as PropType<readonly Layer[]>, required: true },
      next: { type: Array as PropType<readonly Picture[]>, required: true },
    },
    emits: ['cursor', 'failed', 'key', 'picked'],
    setup(props, { slots, expose }) {
      expose({
        nearer: () => stub.nearer(),
        farther: () => stub.farther(),
        whole: () => stub.whole(),
        look: (box: object) => stub.look(box),
      })
      return () =>
        h('div', { class: 'deep', tabindex: 0 }, [
          stub.view === undefined
            ? null
            : slots.default?.({
                view: stub.view,
                size: { width: 912, height: 608 },
                zoomAt: stub.zoomAt,
              }),
        ])
    },
  }),
}))

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        viewer: {
          opening: 'Opening the dataset',
          back: 'Back to {name}',
          backToIt: 'Back to the dataset',
          unread: "The dataset couldn't be read: {why}",
          noFrame: 'The dataset has no frame {n}.',
          noPicture: 'The dataset has no such picture.',
          frame: 'Frame {n} of {of}',
          ofFrame: '{name}, of frame {n}',
          frames: 'Frame',
          before: 'Before',
          after: 'After',
          facts: { name: 'Name', z: 'z' },
          layers: 'Over it',
          kinds: { result: 'A result', labels: 'Labels', image: 'An image', outlines: 'Outlines' },
          strength: 'How strongly {name} is shown',
          percent: '{percent} %',
          nearer: 'Nearer',
          farther: 'Farther',
          whole: 'The whole',
          keys: 'The wheel, or plus and minus, zoom; dragging or the arrows move; 0 shows the whole.',
          framesKeys: 'Page Up and Page Down go to the frame before and after.',
          label: '{what}, in deep zoom',
          failed: "It couldn't be shown: {why}",
          pixels: 'Pixel {x}, {y}',
          um: '{x} µm, {y} µm',
          length: '{length} µm',
          mm: '{length} mm',
          scale: 'Scale bar, {length}',
        },
      },
    },
  })

const burst = datasetOf('liver', 'burst', { frames: 3 })

function world(spec: Parameters<typeof detailsOf>[1] = {}) {
  const made = galleryWorld('liver')
  made.world.datasets = [burst, datasetOf('liver', 'other')]
  made.world.details[burst.id] = detailsOf(burst, spec)
  made.world.frames = [0, 1, 2].map((i) => frameOf(i, { name: i === 1 ? 'the middle' : null }))
  return made
}

/** The viewer at `what` of the burst, over `made`, its socket open. */
async function viewer(what: string, made = world(), page: Component = ViewerPage) {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      {
        path: '/gallery/:dataset/view/:what',
        name: 'viewer',
        component: page,
        props: true,
      },
    ],
  })
  await router.push(`/gallery/${burst.id}/view/${what}`)
  const shown = mount(RouterView, {
    global: { plugins: [strings(), createPinia(), router], provide: made.provide },
    attachTo: document.body,
  })
  await flushPromises()
  made.fake.last('datasets').open()
  await flushPromises()
  const zoom = () => shown.findComponent({ name: 'DeepZoom' })
  const at = () => router.currentRoute.value.params.what
  const press = async (label: string) => {
    await shown
      .findAllComponents(Button)
      .find((b) => b.props('label') === label)!
      .trigger('click')
    await flushPromises()
  }
  const alerts = () => shown.findAll('[role="alert"]').map((one) => one.text())
  const tell = async (...told: Parameters<typeof made.tell>) => {
    made.tell(...told)
    await flushPromises()
  }
  return { ...made, shown, router, zoom, at, press, alerts, tell }
}

const picture = (frame: number): Picture => ({ dataset: burst.id, frame })

beforeEach(() => {
  stub.view = undefined
})

describe('the viewer', () => {
  it('shows the frame asked for, and reads ahead the frame after it', async () => {
    const { shown, zoom, alerts } = await viewer('1')
    expect(shown.get('h1').text()).toBe('burst')
    expect(shown.get('h2').text()).toBe('Frame 1 of 3')
    expect(shown.get('a').text()).toBe('Back to burst')
    expect(shown.get('a').attributes('href')).toBe(`#/gallery/${burst.id}`)
    expect(zoom().props('base')).toEqual({
      key: JSON.stringify(picture(0)),
      picture: picture(0),
      opacity: 1,
    })
    expect(zoom().props('layers')).toEqual([])
    // Nothing lies over it: no section for what would.
    expect(shown.find('.layers').exists()).toBe(false)
    expect(zoom().props('next')).toEqual([picture(1)])
    expect(zoom().props('label')).toBe('Frame 1 of 3, in deep zoom')
    expect(shown.get('.keys').text()).toContain('Page Up and Page Down go to the frame before')
    expect(alerts()).toEqual([])
    // Where the frame was taken; it has no name.
    expect(shown.findAll('[data-fact]').map((f) => [f.attributes('data-fact'), f.text()])).toEqual([
      ['z', '1001.87 µm'],
    ])
  })

  it('reads ahead the frames either side of one in the middle, and says its name', async () => {
    const { shown, zoom } = await viewer('2')
    expect(zoom().props('next')).toEqual([picture(2), picture(0)])
    expect(shown.get('[data-fact="name"]').text()).toBe('the middle')
    const { zoom: last } = await viewer('3')
    expect(last().props('next')).toEqual([picture(1)])
  })

  it('waits for the dataset before it asks for a picture', async () => {
    const made = world()
    let go!: () => void
    made.world.slow[burst.id] = new Promise((resolve) => (go = resolve))
    const { shown, zoom } = await viewer('1', made)
    expect(shown.get('h1').text()).toBe('Opening the dataset')
    expect(shown.get('a').text()).toBe('Back to the dataset')
    expect(zoom().exists()).toBe(false)
    go()
    await flushPromises()
    expect(zoom().props('next')).toEqual([picture(1)])
  })

  it('goes through the frames by the buttons, the slider, and Page Up and Page Down', async () => {
    const { shown, at, press, router } = await viewer('1')
    // None of it adds to the history.
    const pushed = vi.spyOn(router, 'push')
    const button = (label: string) =>
      shown.findAllComponents(Button).find((b) => b.props('label') === label)!
    expect(button('Before').props('disabled')).toBe(true)
    await press('After')
    expect(at()).toBe('2')
    expect(shown.get('h2').text()).toBe('Frame 2 of 3')
    await press('Before')
    expect(at()).toBe('1')
    const slider = shown.get('input[type="range"]')
    expect(slider.attributes('aria-valuetext')).toBe('Frame 1 of 3')
    await slider.setValue(3)
    await flushPromises()
    expect(at()).toBe('3')
    expect(button('After').props('disabled')).toBe(true)
    // Past the last, nowhere.
    await shown.get('.deep').trigger('keydown', { key: 'PageDown' })
    await flushPromises()
    expect(at()).toBe('3')
    await shown.get('.deep').trigger('keydown', { key: 'PageUp' })
    await flushPromises()
    expect(at()).toBe('2')
    await shown.get('.deep').trigger('keydown', { key: 'PageDown' })
    await flushPromises()
    expect(at()).toBe('3')
    expect(pushed).not.toHaveBeenCalled()
  })

  it('has no slider for a dataset of one frame', async () => {
    const made = world()
    made.world.datasets = [{ ...burst, frames: 1 }]
    const { shown, zoom } = await viewer('1', made)
    expect(shown.get('h2').text()).toBe('Frame 1 of 1')
    expect(shown.find('input[type="range"]').exists()).toBe(false)
    expect(zoom().props('next')).toEqual([])
    // No frames to go through by the keys.
    expect(shown.get('.keys').text()).not.toContain('Page Up')
  })

  it('says a frame isn’t there, and asks for no picture', async () => {
    const { zoom, alerts } = await viewer('4')
    expect(alerts()).toEqual(['The dataset has no frame 4.'])
    expect(zoom().exists()).toBe(false)
    // What isn't a frame's number is a picture's id, which it hasn't.
    for (const what of ['0', 'abc', '1.5']) {
      const { zoom: none, alerts: said } = await viewer(what)
      expect(said()).toEqual(['The dataset has no such picture.'])
      expect(none().exists()).toBe(false)
    }
  })

  it('says why a dataset couldn’t be read', async () => {
    const made = world()
    made.world.refuses['/datasets/get'] = 'not_found: no dataset id-burst'
    const { zoom, alerts } = await viewer('1', made)
    expect(alerts()).toEqual([expect.stringMatching(/^The dataset couldn't be read: /)])
    expect(zoom().exists()).toBe(false)
  })

  it('says where the cursor is in µm, to the step of a pixel', async () => {
    const { shown, zoom } = await viewer('1')
    const where = () => shown.get('[data-cursor]').text()
    expect(where()).toBe('')
    zoom().vm.$emit('cursor', { x: 10.4, y: 20.9 })
    await flushPromises()
    // 0.12 µm a pixel: tenths of a µm.
    expect(where()).toBe('1.2 µm, 2.5 µm')
    zoom().vm.$emit('cursor', undefined)
    await flushPromises()
    expect(where()).toBe('')
  })

  it('says where the cursor is in pixels, when a pixel’s size isn’t known', async () => {
    for (const size of [0, null]) {
      const { shown, zoom } = await viewer('1', world({ pixel_size_um: size as number }))
      zoom().vm.$emit('cursor', { x: 10.9, y: 20.2 })
      await flushPromises()
      expect(shown.get('[data-cursor]').text()).toBe('Pixel 10, 20')
    }
  })

  it('draws a scale bar of 1, 2 or 5 × 10ⁿ µm, as near as the picture is brought', async () => {
    stub.view = { x: 0, y: 0, scale: 2 }
    const { shown } = await viewer('1')
    // 0.12 µm a pixel at 2 CSS pixels each: 60 CSS pixels are 3.6 µm, so 5 µm, 83⅓ long.
    const bar = shown.get('[role="img"]')
    expect(bar.attributes('aria-label')).toBe('Scale bar, 5 µm')
    expect(bar.attributes('data-length')).toBe('5')
    expect(bar.get('.bar').attributes('style')).toContain('inline-size: 83.333')
    // 60 CSS pixels of 800 µm: 1,000 µm, which is 1 mm.
    stub.view = { x: 0, y: 0, scale: 0.009 }
    const { shown: mm } = await viewer('1')
    expect(mm.get('[role="img"]').attributes('aria-label')).toBe('Scale bar, 1 mm')
    // Far off, in mm.
    stub.view = { x: 0, y: 0, scale: 0.0001 }
    const { shown: far } = await viewer('1')
    expect(far.get('[role="img"]').attributes('aria-label')).toBe('Scale bar, 100 mm')
  })

  it('draws no scale bar when a pixel’s size isn’t known', async () => {
    stub.view = { x: 0, y: 0, scale: 2 }
    const { shown } = await viewer('1', world({ pixel_size_um: 0 }))
    expect(shown.find('[role="img"]').exists()).toBe(false)
  })

  it('says why a picture couldn’t be shown, until the next one is', async () => {
    const { zoom, alerts } = await viewer('1')
    zoom().vm.$emit('failed', 'not_found: no frame 0')
    await flushPromises()
    expect(alerts()).toEqual(["It couldn't be shown: not_found: no frame 0"])
    zoom().vm.$emit('failed', undefined)
    await flushPromises()
    expect(alerts()).toEqual([])
  })

  it('brings the picture nearer, farther and whole by its buttons', async () => {
    const asked: string[] = []
    stub.nearer = () => asked.push('nearer')
    stub.farther = () => asked.push('farther')
    stub.whole = () => asked.push('whole')
    const { press } = await viewer('1')
    await press('Nearer')
    await press('Farther')
    await press('The whole')
    expect(asked).toEqual(['nearer', 'farther', 'whole'])
  })

  it('is kept current as its dataset changes, not as another does', async () => {
    const { shown, zoom, tell, world: w, asked } = await viewer('3')
    const gets = () => asked.filter((one) => one.startsWith('POST /datasets/get ')).length
    const had = gets()
    await tell('renamed', w.datasets[1]!)
    expect(gets()).toBe(had)
    w.datasets = [{ ...burst, frames: 4 }, w.datasets[1]!]
    await tell('files', burst)
    expect(gets()).toBe(had + 1)
    expect(shown.get('h2').text()).toBe('Frame 3 of 4')
    expect(zoom().props('next')).toEqual([picture(3), picture(1)])
  })
})

describe('what lies over a frame', () => {
  const labels = { channels: 1, sample: 'u16', pixel_size_um: 0.25 }
  const flat = resultOf(burst, 'flat')
  /** The burst with a result of its 3 frames and labels made of its first, and labels, a pyramid
   * and a table of its own. */
  function results() {
    const made = world()
    made.world.datasets = [...made.world.datasets, { ...flat.dataset, frames: 3 }]
    made.world.results[burst.id] = [{ ...flat, dataset: { ...flat.dataset, frames: 3 } }]
    made.world.artifacts[flat.dataset.id] = [
      artifactOf(flat.dataset, 'nuclei', 'image', { frame: 0, about: labels }),
    ]
    made.world.artifacts[burst.id] = [
      artifactOf(burst, 'mask', 'image', { frame: 1, about: labels }),
      artifactOf(burst, 'overview', 'pyramid', { about: { pixel_size_um: 2 } }),
      artifactOf(burst, 'counts', 'table', { frame: 0 }),
    ]
    return made
  }
  const offered = (shown: Awaited<ReturnType<typeof viewer>>['shown']) =>
    shown.findAll('[data-layer]').map((one) => one.text())
  const choose = async (shown: Awaited<ReturnType<typeof viewer>>['shown'], n: number) => {
    await shown.findAll('[data-layer] button[role="checkbox"]')[n]!.trigger('click')
    await flushPromises()
  }

  it('offers the frame’s result, then what was made of the frame, none of it shown', async () => {
    const { shown, zoom } = await viewer('1', results())
    expect(offered(shown)).toEqual(['flat A result', 'nuclei Labels'])
    expect(zoom().props('layers')).toEqual([])
  })

  it('lays what is chosen over the frame, as strongly as asked, and takes it away', async () => {
    const { shown, zoom } = await viewer('1', results())
    await choose(shown, 1)
    const nuclei = { labels: 'id-nuclei' }
    expect(zoom().props('layers')).toEqual([
      { key: JSON.stringify(nuclei), picture: nuclei, opacity: 0.6 },
    ])
    const strength = shown.get('[data-layer] input[type="range"]')
    expect(strength.attributes('aria-label')).toBe('How strongly nuclei is shown')
    expect(strength.attributes('aria-valuetext')).toBe('60 %')
    await strength.setValue(0.25)
    await flushPromises()
    expect(zoom().props('layers')).toMatchObject([{ opacity: 0.25 }])
    expect(strength.attributes('aria-valuetext')).toBe('25 %')
    await choose(shown, 0)
    // In the order offered: the result first.
    expect(zoom().props('layers')).toMatchObject([
      { picture: { dataset: flat.dataset.id, frame: 0 }, opacity: 0.6 },
      { picture: nuclei, opacity: 0.25 },
    ])
    await choose(shown, 1)
    expect(zoom().props('layers')).toMatchObject([{ picture: { dataset: flat.dataset.id } }])
  })

  it('keeps what is chosen from one frame to the next, and offers each frame its own', async () => {
    const { shown, zoom, press } = await viewer('1', results())
    await choose(shown, 0)
    await press('After')
    expect(offered(shown)).toEqual(['flat A result', 'mask Labels'])
    expect(zoom().props('layers')).toEqual([
      {
        key: JSON.stringify({ dataset: flat.dataset.id, frame: 1 }),
        picture: { dataset: flat.dataset.id, frame: 1 },
        opacity: 0.6,
      },
    ])
  })

  it('is kept current as a result of the dataset is made', async () => {
    const made = world()
    const { shown, tell, world: w } = await viewer('1', made)
    expect(offered(shown)).toEqual([])
    w.datasets = [...w.datasets, { ...flat.dataset, frames: 3 }]
    w.results[burst.id] = [{ ...flat, dataset: { ...flat.dataset, frames: 3 } }]
    await tell('made', flat.dataset, burst.id)
    expect(offered(shown)).toEqual(['flat A result'])
  })

  it('shows labels by themselves, at their artifact’s id, with their own pixel', async () => {
    const { shown, zoom } = await viewer('id-mask', results())
    expect(shown.get('h2').text()).toBe('mask, of frame 2')
    expect(shown.get('.keys').text()).not.toContain('Page Up')
    expect(zoom().props('base')).toMatchObject({ picture: { labels: 'id-mask' } })
    expect(zoom().props('next')).toEqual([])
    expect(shown.find('input[type="range"]').exists()).toBe(false)
    expect(shown.find('[data-layer]').exists()).toBe(false)
    zoom().vm.$emit('cursor', { x: 10, y: 20 })
    await flushPromises()
    expect(shown.get('[data-cursor]').text()).toBe('2.5 µm, 5.0 µm')
  })

  it('shows a pyramid by itself as a picture', async () => {
    const { shown, zoom } = await viewer('id-overview', results())
    // Of no one frame: its name alone.
    expect(shown.get('h2').text()).toBe('overview')
    expect(zoom().props('base')).toMatchObject({ picture: 'id-overview' })
    zoom().vm.$emit('cursor', { x: 10, y: 20 })
    await flushPromises()
    expect(shown.get('[data-cursor]').text()).toBe('20 µm, 40 µm')
  })

  it('says the dataset has no such picture, for a table or what it hasn’t', async () => {
    for (const what of ['id-counts', 'id-nothing']) {
      const { zoom, alerts } = await viewer(what, results())
      expect(alerts()).toEqual(['The dataset has no such picture.'])
      expect(zoom().exists()).toBe(false)
    }
  })

  describe('as the page that holds it gives', () => {
    const heard: KeyboardEvent[] = []
    const outlines: unknown[] = []
    const picked: unknown[][] = []
    /** The viewer, what lies over a frame and what more is in the pane saying what they are given;
     * its keys heard, and `Delete` taken. A functional component, as the stub is the file's one. */
    const key = (event: KeyboardEvent) => {
      heard.push(event)
      if (event.key === 'Delete') event.preventDefault()
    }
    const Holder: FunctionalComponent<{ dataset: string; what: string }> = (props) =>
      h(
        ViewerPage,
        {
          ...props,
          onKey: key,
          onOutlines: (chosen: unknown) => outlines.push(chosen),
          onPicked: (at: unknown, scale: unknown) => picked.push([at, scale]),
        },
        {
          over: (given: { view: View; size: unknown; zoomAt: unknown; pixel: unknown }) =>
            h('i', {
              class: 'over',
              'data-view': JSON.stringify(given.view),
              'data-size': JSON.stringify(given.size),
              'data-zooms': String(given.zoomAt === stub.zoomAt),
              'data-pixel': String(given.pixel),
            }),
          tools: ({ pixel }: { pixel: number | undefined }) =>
            h('b', { class: 'tools' }, String(pixel)),
          below: (given: { pixel: number | undefined; tables: unknown }) =>
            h(
              'u',
              { class: 'below', 'data-tables': JSON.stringify(given.tables) },
              String(given.pixel),
            ),
        },
      )
    Holder.props = ['dataset', 'what']

    beforeEach(() => {
      heard.length = 0
      outlines.length = 0
      picked.length = 0
    })

    it('lays what it gives over a frame, and adds to the pane', async () => {
      stub.view = { x: 1, y: 2, scale: 0.5 }
      const { shown } = await viewer('2', world(), Holder)
      const over = shown.get('.deep .over')
      expect(JSON.parse(over.attributes('data-view')!)).toEqual(stub.view)
      expect(JSON.parse(over.attributes('data-size')!)).toEqual({ width: 912, height: 608 })
      expect(over.attributes('data-zooms')).toBe('true')
      expect(over.attributes('data-pixel')).toBe('0.12')
      // The scale bar over it.
      const drawn = [...shown.element.querySelectorAll('.deep > *')].map((one) => one.className)
      expect(drawn).toEqual(['over', 'scale'])
      expect(shown.get('.tools').text()).toBe('0.12')
      // In the pane, after what lies over the frame and before the zoom's buttons.
      const order = [...shown.element.querySelectorAll('.tools, .zoom')].map((one) => one.className)
      expect(order).toEqual(['tools', 'zoom'])
    })

    it('looks at a box of the frame as it asks', async () => {
      const looked: object[] = []
      stub.look = (box) => looked.push(box)
      const { shown } = await viewer('1', world(), Holder)
      const box = { left: 1, top: 2, right: 3, bottom: 4 }
      ;(shown.findComponent(ViewerPage).vm as unknown as { look: (box: object) => void }).look(box)
      expect(looked).toEqual([box])
    })

    it('gives it the picture’s keys before the picture acts on them', async () => {
      const { zoom } = await viewer('1', world(), Holder)
      const pressed = new KeyboardEvent('keydown', { key: 'Delete', cancelable: true })
      zoom().vm.$emit('key', pressed)
      expect(heard).toEqual([pressed])
      expect(pressed.defaultPrevented).toBe(true)
    })

    it('gives it nothing for a picture that isn’t a frame', async () => {
      stub.view = { x: 1, y: 2, scale: 0.5 }
      const { shown } = await viewer('id-mask', results(), Holder)
      expect(shown.find('.deep').exists()).toBe(true)
      expect(shown.find('.over').exists()).toBe(false)
      expect(shown.find('.tools').exists()).toBe(false)
      expect(shown.find('.below').exists()).toBe(false)
    })

    it('offers it the outlines found in the frame, and tells it of those chosen', async () => {
      const made = results()
      const found = artifactOf(flat.dataset, 'found', 'annotations', { frame: 0 })
      const path = 'artifacts/id-found/annotations.json'
      found.info.files = [{ path, kind: 'annotations', bytes: 99 }]
      made.world.artifacts[flat.dataset.id]!.push(found)
      const { shown, zoom } = await viewer('1', made, Holder)
      expect(offered(shown)).toEqual(['flat A result', 'nuclei Labels', 'found Outlines'])
      // Told as it opens: none.
      expect(outlines).toEqual([[]])
      await choose(shown, 2)
      const chosen = {
        id: `${flat.dataset.id}/cells.count/found`,
        name: 'found',
        kind: 'outlines',
        artifact: 'id-found',
        dataset: flat.dataset.id,
        path,
      }
      expect(outlines).toEqual([[], [chosen]])
      // Drawn by the page that holds it: not a picture, nor as strongly as asked.
      expect(zoom().props('layers')).toEqual([])
      expect(shown.find('[data-layer="found"] input[type="range"]').exists()).toBe(false)
      // Not told again for a picture chosen.
      await choose(shown, 1)
      expect(outlines).toHaveLength(2)
      await choose(shown, 2)
      expect(outlines).toEqual([[], [chosen], []])
    })

    it('tells it where the picture was clicked, and at what scale', async () => {
      const { zoom } = await viewer('1', world(), Holder)
      zoom().vm.$emit('picked', { x: 5, y: 6 }, 0.25)
      expect(picked).toEqual([[{ x: 5, y: 6 }, 0.25]])
    })

    it('adds under the picture, with the tables made of the frame', async () => {
      const made = results()
      made.world.artifacts[flat.dataset.id]!.push(
        artifactOf(flat.dataset, 'spots', 'table', { frame: 0 }),
        artifactOf(flat.dataset, 'later', 'table', { frame: 1 }),
      )
      const { shown } = await viewer('1', made, Holder)
      const below = shown.get('.stage > .below')
      expect(below.text()).toBe('0.12')
      expect(JSON.parse(below.attributes('data-tables')!)).toEqual([
        { id: 'id-counts', name: 'counts' },
        { id: 'id-spots', name: 'spots' },
      ])
      // Between the picture and its status line.
      const order = [...shown.element.querySelectorAll('.stage > *')].map((one) => one.className)
      expect(order).toEqual(['deep picture', 'below', 'status'])
    })
  })
})
