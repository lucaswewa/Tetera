// Deep zoom's wrapper (P4.08b′) over OpenSeadragon by hand and a server by hand: a frame shown once
// the tiles for the view have come, the one before kept until then; one passed while it loads let
// go, its requests with it; the frames either side read ahead, and that let go too; a picture that
// can't be had said, and nothing left looking like it; and the app's keys, and a zoom about a point.
import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { answering, response, silent, type Recorded } from '../../../test/fetch'
import media from '../../../test/media.json'
import type { Picture } from '../../api/media'
import { LET_GO, openDeepZoom, turns, type Layer, type Size, type View } from './deepZoom'

/** OpenSeadragon by hand: its viewers, each the pictures added to it, as the wrapper sees them. */
const fake = vi.hoisted(() => {
  type Handler = (event: Record<string, unknown>) => void
  class Handlers {
    readonly handlers: Record<string, Handler[]> = {}
    addHandler(name: string, handler: Handler) {
      ;(this.handlers[name] ??= []).push(handler)
    }
    raise(name: string, event: Record<string, unknown> = {}) {
      for (const handler of this.handlers[name] ?? []) handler(event)
    }
  }
  class Item extends Handlers {
    opacity = -1
    removed = false
    loaded = false
    constructor(readonly source: Record<string, unknown>) {
      super()
    }
    override raise(name: string, event: Record<string, unknown> = {}) {
      if (name === 'fully-loaded-change') this.loaded = event.fullyLoaded === true
      super.raise(name, event)
    }
    getFullyLoaded() {
      return this.loaded
    }
    setOpacity(opacity: number) {
      this.opacity = opacity
    }
    viewportToImageZoom(zoom: number) {
      return zoom * 0.5
    }
    imageToViewportZoom(zoom: number) {
      return zoom * 2
    }
    imageToViewportCoordinates(x: number, y: number) {
      return { x: x / 1_000, y: y / 1_000 }
    }
  }
  interface Added {
    readonly options: { tileSource: Record<string, unknown>; [name: string]: unknown }
    item?: Item
  }
  class Viewer extends Handlers {
    readonly added: Added[] = []
    readonly calls: unknown[][] = []
    destroyed = false
    /** How near the view is, as the library says it; and each time the drawing's smoothing was
     * turned on or off. */
    zoom = 3
    /** The view's bounds, the whole picture's as `home` shows it unless changed. */
    bounds = { x: 0, y: -0.1, width: 1, height: 0.8 }
    readonly smoothing: boolean[] = []
    readonly drawer = {
      setImageSmoothingEnabled: (smooth: boolean) => this.smoothing.push(smooth),
      sketchContext: null as { imageSmoothingEnabled: boolean } | null,
    }
    readonly world = { removeItem: (item: Item) => (item.removed = true) }
    readonly viewport = {
      zoomBy: (by: number, about?: { x: number; y: number }) => {
        this.calls.push(about === undefined ? ['zoomBy', by] : ['zoomBy', by, about.x, about.y])
        return { applyConstraints: () => this.calls.push(['constrained']) }
      },
      pointFromPixel: ({ x, y }: { x: number; y: number }, current: boolean) => {
        this.calls.push(['pointFromPixel', current])
        return { x: x / 100, y: y / 100 }
      },
      panBy: (by: { x: number; y: number }) => {
        this.calls.push(['panBy', by.x, by.y])
        return { applyConstraints: () => this.calls.push(['constrained']) }
      },
      deltaPointsFromPixels: ({ x, y }: { x: number; y: number }) => ({ x: x / 100, y: y / 100 }),
      goHome: () => this.calls.push(['home']),
      panTo: ({ x, y }: { x: number; y: number }) => this.calls.push(['panTo', x, y]),
      zoomTo: (zoom: number) => this.calls.push(['zoomTo', zoom]),
      applyConstraints: () => this.calls.push(['constrained']),
      getZoom: () => this.zoom,
      getBounds: () => this.bounds,
      getHomeBounds: () => ({ x: 0, y: -0.1, width: 1, height: 0.8 }),
      pixelFromPoint: () => ({ x: 12, y: 34 }),
    }
    constructor(readonly options: Record<string, unknown>) {
      super()
    }
    addTiledImage(options: Added['options']) {
      this.added.push({ options })
    }
    destroy() {
      this.destroyed = true
    }
  }
  return {
    ...{ Item, Viewer, viewers: [] as Viewer[] },
    /** What was said in the library's console, and the library, as the wrapper has left it. */
    ...{ errors: [] as unknown[][], library: undefined as unknown as { console: Console } },
  }
})
vi.mock('openseadragon', () => {
  const OpenSeadragon = Object.assign(
    (options: Record<string, unknown>) => {
      const viewer = new fake.Viewer(options)
      fake.viewers.push(viewer)
      return viewer
    },
    {
      TileSource: class {
        constructor(options: Record<string, unknown>) {
          Object.assign(this, options)
        }
      },
      console: { error: (...args: unknown[]) => fake.errors.push(args) },
      Point: class {
        constructor(
          readonly x: number,
          readonly y: number,
        ) {}
      },
    },
  )
  fake.library = OpenSeadragon as unknown as typeof fake.library
  return { default: OpenSeadragon }
})

type Item = InstanceType<typeof fake.Item>
/** A tile's download, as OpenSeadragon starts it. */
interface Job {
  src: string
  finish: (data: unknown, request: null, type: string) => void
  fail: (why: string, request: null) => void
}
interface Source {
  width: number
  height: number
  tileSize: number
  tileOverlap: number
  minLevel: number
  getTileUrl: (level: number, x: number, y: number) => string
  downloadTileStart: (job: Job) => void
}

const picture = (frame: number): Picture => ({ dataset: 'd', frame })
const layer = (frame: number, opacity = 1): Layer => ({
  key: `frame ${frame}`,
  picture: picture(frame),
  opacity,
})
const tileOf = (frame: number, level: number, at = '0_0') =>
  `/api/v1/datasets/d/frames/${frame}/image_files/${level}/${at}.jpg`

/** A wrapper over a server by hand: the frames `refused` not had, and of the rest the tiles
 * `refusing` names refused, those `held` names unanswered until let go, and the others had. */
function wrapped({ still = false, refused = [] as number[] } = {}) {
  const held = new Set<string>()
  /** Tiles answered only once their answer is given, by `answer`. */
  const waiting = new Map<string, () => void>()
  const refusing = new Set<string>()
  const { api, asked } = answering((request): Recorded | Promise<Response> => {
    const path = new URL(request.url).pathname
    const frame = Number(/\/frames\/(\d+)\//.exec(path)?.[1])
    if (refused.includes(frame)) return media.noDataset
    if (held.has(path)) return silent(request)
    if (waiting.has(path))
      return new Promise((answer) =>
        waiting.set(path, () =>
          answer(response({ status: 200, type: 'image/jpeg', body: 'jpeg' })),
        ),
      )
    if (path.endsWith('.dzi')) return media.dzi
    if (refusing.has(path)) return media.pastEdge
    return Promise.resolve(response({ status: 200, type: 'image/jpeg', body: 'jpeg' }))
  })
  const told = {
    views: [] as View[],
    shown: [] as (Size | undefined)[],
    failed: [] as string[],
    picked: [] as unknown[][],
    sharp: [] as boolean[],
  }
  const zoom = openDeepZoom(
    document.createElement('div'),
    api,
    {
      view: (view) => told.views.push(view),
      shown: (size) => told.shown.push(size),
      failed: (why) => told.failed.push(why),
      picked: (at, scale) => told.picked.push([at, scale]),
      sharp: (now) => told.sharp.push(now),
    },
    still,
  )
  const viewer = fake.viewers.at(-1)!
  const source = (n: number) => viewer.added[n]!.options.tileSource as unknown as Source
  /** OpenSeadragon has added picture `n`. */
  const added = (n: number) => {
    const item = new fake.Item(viewer.added[n]!.options.tileSource)
    viewer.added[n]!.item = item
    ;(viewer.added[n]!.options.success as (event: { item: Item }) => void)({ item })
    return item
  }
  /** The tiles for the view of picture `n` have come. */
  const full = async (n: number) => {
    viewer.added[n]!.item!.raise('fully-loaded-change', { fullyLoaded: true })
    await flushPromises()
  }
  /** OpenSeadragon asks for tile `at` of `level` of picture `n`: what became of it. */
  const download = (n: number, level: number, at: [number, number]) => {
    const ended: unknown[][] = []
    source(n).downloadTileStart({
      src: source(n).getTileUrl(level, ...at),
      finish: (data, _, type) => ended.push(['finished', type, data instanceof Blob]),
      fail: (why) => ended.push(['failed', why]),
    })
    return ended
  }
  const paths = () => asked.map((request) => new URL(request.url).pathname)
  const signalOf = (path: string) => asked.find((r) => new URL(r.url).pathname === path)!.signal
  return {
    ...{ zoom, viewer, told, asked, held, waiting, refusing },
    ...{ source, added, full, download, paths, signalOf },
  }
}

beforeEach(() => {
  fake.viewers.length = 0
})

describe('deep zoom', () => {
  it('is a viewer without its library’s buttons and keys, still for one who asks', () => {
    const { viewer } = wrapped()
    expect(viewer.options).toMatchObject({
      drawer: 'canvas',
      keyboardNavEnabled: false,
      showNavigationControl: false,
      animationTime: 0.4,
      imageLoaderLimit: 16,
      maxTilesPerFrame: 16,
    })
    expect(wrapped({ still: true }).viewer.options.animationTime).toBe(0)
  })

  it('shows a frame once the tiles for the view have come, then reads the next one ahead', async () => {
    const { zoom, viewer, told, source, added, full, paths } = wrapped()
    zoom.show(layer(0), [], [picture(1)])
    await flushPromises()
    expect(paths()).toEqual(['/api/v1/datasets/d/frames/0/image.dzi'])
    expect(viewer.added[0]!.options).toMatchObject({ width: 1, opacity: 0, preload: true })
    // 600 × 400: its coarsest level asked for is 8, under which a picture is one tile.
    expect(source(0)).toMatchObject({
      width: 600,
      height: 400,
      tileSize: 256,
      tileOverlap: 0,
      minLevel: 8,
    })
    expect(source(0).getTileUrl(9, 2, 1)).toBe(tileOf(0, 9, '2_1'))
    // Told of the view before anything is shown: nothing to say.
    viewer.raise('update-viewport')
    const item = added(0)
    item.raise('fully-loaded-change', { fullyLoaded: false })
    await flushPromises()
    expect(told.shown).toEqual([])
    expect(told.views).toEqual([])
    expect(item.opacity).toBe(-1)
    await full(0)
    expect(item.opacity).toBe(1)
    expect(told.shown).toEqual([{ width: 600, height: 400 }])
    expect(told.views).toEqual([{ x: 12, y: 34, scale: 1.5 }])
    expect(paths().at(-1)).toBe(tileOf(1, 8))
    // As the view moves, it is told.
    viewer.raise('update-viewport')
    expect(told.views).toHaveLength(2)
    // Whether the picture shown is sharp, as the library says of it: as it is shown, then as
    // it changes.
    expect(told.sharp).toEqual([true])
    item.raise('fully-loaded-change', { fullyLoaded: false })
    item.raise('fully-loaded-change', { fullyLoaded: true })
    expect(told.sharp).toEqual([true, false, true])
  })

  it('tells of a click that isn’t a drag, at the picture’s pixel', async () => {
    const { zoom, viewer, told, added, full } = wrapped()
    // Before the picture is placed: nothing to say.
    viewer.raise('canvas-click', { quick: true, position: { x: 42, y: 49 } })
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(0)
    await full(0)
    viewer.raise('canvas-click', { quick: false, position: { x: 42, y: 49 } })
    expect(told.picked).toEqual([])
    // The picture's corner at (12, 34), 1.5 CSS pixels to its pixel.
    viewer.raise('canvas-click', { quick: true, position: { x: 42, y: 49 } })
    expect(told.picked).toEqual([[{ x: 20, y: 10 }, 1.5]])
  })

  it('shows the whole picture whole again as its box changes size, but not a nearer view', () => {
    const { viewer } = wrapped()
    // Whole as the box changes: whole again once the library has resized the view.
    viewer.raise('update-viewport')
    viewer.raise('resize')
    viewer.bounds = { x: 0.05, y: -0.05, width: 0.9, height: 0.7 }
    viewer.calls.length = 0
    viewer.raise('update-viewport')
    expect(viewer.calls).toEqual([['home']])
    // Once.
    viewer.calls.length = 0
    viewer.raise('update-viewport')
    expect(viewer.calls).toEqual([])
    // Nearer, or moved, as the box changes: as the library leaves it.
    for (const bounds of [
      { x: 0.2, y: 0.1, width: 0.5, height: 0.4 },
      { x: 0.1, y: -0.1, width: 1, height: 0.8 },
    ]) {
      viewer.bounds = bounds
      viewer.raise('update-viewport')
      viewer.raise('resize')
      viewer.raise('update-viewport')
      expect(viewer.calls).toEqual([])
    }
  })

  it('looks at a box of the picture, nearer if it is too small to see', async () => {
    const { zoom, viewer, added, full } = wrapped()
    const small = { left: 100, top: 200, right: 120, bottom: 232 }
    // Before the picture is placed: nowhere to look.
    zoom.look(small)
    expect(viewer.calls).toEqual([])
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(0)
    await full(0)
    // 1.5 CSS pixels to the picture's: 32 of its pixels are 48, brought to 64.
    zoom.look(small)
    expect(viewer.calls).toEqual([
      ['panTo', 0.11, 0.216],
      ['zoomTo', (64 / 32) * 2],
      ['constrained'],
    ])
    viewer.calls.length = 0
    zoom.look({ left: 0, top: 0, right: 10, bottom: 43 })
    expect(viewer.calls).toEqual([['panTo', 0.005, 0.0215], ['constrained']])
    viewer.calls.length = 0
    // A point, its side taken as a pixel.
    zoom.look({ left: 5, top: 5, right: 5, bottom: 5 })
    expect(viewer.calls).toEqual([['panTo', 0.005, 0.005], ['zoomTo', 128], ['constrained']])
  })

  it('gives a small picture all its levels', async () => {
    const { zoom, source } = wrapped()
    media.dzi.body = media.dzi.body.replace('Width="600" Height="400"', 'Width="100" Height="60"')
    try {
      zoom.show(layer(0), [], [])
      await flushPromises()
      expect(source(0).minLevel).toBe(7)
    } finally {
      media.dzi.body = media.dzi.body.replace('Width="100" Height="60"', 'Width="600" Height="400"')
    }
  })

  it('fetches tiles through the app’s client', async () => {
    const { zoom, download, paths } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    const ended = download(0, 9, [1, 0])
    await flushPromises()
    expect(paths().at(-1)).toBe(tileOf(0, 9, '1_0'))
    expect(ended).toEqual([['finished', 'rasterBlob', true]])
  })

  it('keeps the frame shown until the next one’s tiles have come, then lets it go', async () => {
    const { zoom, told, added, full } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    const first = added(0)
    await full(0)
    zoom.show(layer(1), [], [])
    await flushPromises()
    const second = added(1)
    await flushPromises()
    expect([first.opacity, first.removed, second.opacity]).toEqual([1, false, -1])
    await full(1)
    expect([first.removed, second.opacity]).toEqual([true, 1])
    expect(told.shown).toHaveLength(2)
    // Sharp as each is shown; the first, let go, tells no more.
    expect(told.sharp).toEqual([true, true])
    first.raise('fully-loaded-change', { fullyLoaded: false })
    expect(told.sharp).toEqual([true, true])
    second.raise('fully-loaded-change', { fullyLoaded: false })
    expect(told.sharp).toEqual([true, true, false])
  })

  it('asks the server for four tiles at once, however many OpenSeadragon has on their way', async () => {
    const { zoom, waiting, added, download, paths } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(0)
    const at = [0, 1, 2, 3, 4, 5].map((x) => [x, 0] as [number, number])
    for (const [x] of at) waiting.set(tileOf(0, 9, `${x}_0`), () => undefined)
    const ended = at.map((one) => download(0, 9, one))
    await flushPromises()
    const tiles = () => paths().filter((path) => path.includes('image_files'))
    expect(tiles()).toEqual([0, 1, 2, 3].map((x) => tileOf(0, 9, `${x}_0`)))
    // One answered, the next is asked; and so on, in their order.
    waiting.get(tileOf(0, 9, '1_0'))!()
    await flushPromises()
    expect(tiles()).toHaveLength(5)
    expect(tiles().at(-1)).toBe(tileOf(0, 9, '4_0'))
    for (const x of [0, 2, 3, 4]) waiting.get(tileOf(0, 9, `${x}_0`))!()
    await flushPromises()
    waiting.get(tileOf(0, 9, '5_0'))!()
    await flushPromises()
    expect(tiles()).toHaveLength(6)
    expect(ended.every((one) => one.length === 1 && one[0]![0] === 'finished')).toBe(true)
  })

  it('takes turns, passing each on to the next waiting, never more out than its most', async () => {
    const { take, give } = turns(2)
    const order: string[] = []
    const one = (name: string) => take().then(() => order.push(name))
    void one('a')
    void one('b')
    void one('c')
    await flushPromises()
    expect(order).toEqual(['a', 'b'])
    give()
    // Passed on, not freed: one taken meanwhile waits behind it.
    void one('d')
    await flushPromises()
    expect(order).toEqual(['a', 'b', 'c'])
    give()
    give()
    await flushPromises()
    expect(order).toEqual(['a', 'b', 'c', 'd'])
    // Freed with none waiting: the next goes at once.
    give()
    void one('e')
    await flushPromises()
    expect(order).toEqual(['a', 'b', 'c', 'd', 'e'])
  })

  it('lets go a frame passed while it loads, and its tiles’ requests', async () => {
    const { zoom, viewer, told, held, added, full, download, signalOf } = wrapped()
    held.add(tileOf(0, 8))
    zoom.show(layer(0), [], [picture(1)])
    await flushPromises()
    const passed = added(0)
    const ended = download(0, 8, [0, 0])
    await flushPromises()
    zoom.show(layer(1), [], [])
    await flushPromises()
    expect(passed.removed).toBe(true)
    expect(signalOf(tileOf(0, 8)).aborted).toBe(true)
    // Let go, not refused: the tile isn't said to have failed.
    expect(ended).toEqual([['failed', LET_GO]])
    expect(told.failed).toEqual([])
    // Nor is one OpenSeadragon starts from its queue after.
    expect(download(0, 8, [1, 0])).toEqual([])
    await flushPromises()
    added(1)
    await full(1)
    expect(told.shown).toEqual([{ width: 600, height: 400 }])
    // Its success, late, adds nothing.
    expect(viewer.added).toHaveLength(2)
  })

  it('lets go a frame passed before its DZI file has come', async () => {
    const { zoom, viewer, told, held, paths, signalOf } = wrapped()
    held.add('/api/v1/datasets/d/frames/0/image.dzi')
    zoom.show(layer(0), [], [])
    await flushPromises()
    zoom.show(layer(1), [], [])
    await flushPromises()
    expect(signalOf('/api/v1/datasets/d/frames/0/image.dzi').aborted).toBe(true)
    expect(paths()).toContain('/api/v1/datasets/d/frames/1/image.dzi')
    expect(viewer.added).toHaveLength(1)
    expect(told.failed).toEqual([])
  })

  it('removes a picture let go whose success comes late', async () => {
    const { zoom, added } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    zoom.show(layer(1), [], [])
    await flushPromises()
    expect(added(0).removed).toBe(true)
  })

  it('lets go the frames read ahead when another is asked for', async () => {
    const { zoom, held, added, full, signalOf, paths } = wrapped()
    held.add(tileOf(1, 8))
    zoom.show(layer(0), [], [picture(1), picture(2)])
    await flushPromises()
    added(0)
    await full(0)
    zoom.show(layer(3), [], [])
    await flushPromises()
    expect(signalOf(tileOf(1, 8)).aborted).toBe(true)
    // And reads no more of them.
    expect(paths()).not.toContain(tileOf(2, 8))
  })

  it('reads the rest ahead when one can’t be had', async () => {
    const { zoom, refusing, added, full, paths } = wrapped({ refused: [2] })
    refusing.add(tileOf(1, 8))
    zoom.show(layer(0), [], [picture(1), picture(2), picture(3)])
    await flushPromises()
    added(0)
    await full(0)
    expect(paths().slice(-3)).toEqual([tileOf(1, 8), tileOf(2, 8), tileOf(3, 8)])
  })

  it('asks for the same picture once', async () => {
    const { zoom, viewer, added, full } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(0)
    await full(0)
    zoom.show(layer(0), [], [])
    await flushPromises()
    expect(viewer.added).toHaveLength(1)
  })

  it('says why a picture can’t be had, and leaves nothing looking like the one before', async () => {
    const { zoom, told, added, full } = wrapped({ refused: [1] })
    zoom.show(layer(0), [], [])
    await flushPromises()
    const first = added(0)
    await full(0)
    zoom.show(layer(1), [], [])
    await flushPromises()
    expect(told.failed).toEqual(['no dataset nothing'])
    expect(told.shown).toEqual([{ width: 600, height: 400 }, undefined])
    expect(first.removed).toBe(true)
    // And the one before can be had again.
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(1)
    await full(1)
    expect(told.shown.at(-1)).toEqual({ width: 600, height: 400 })
  })

  it('says why a tile can’t be had, and shows nothing for its picture', async () => {
    const { zoom, told, refusing, added, download } = wrapped()
    refusing.add(tileOf(0, 9, '1_0'))
    zoom.show(layer(0), [], [])
    await flushPromises()
    const item = added(0)
    const ended = download(0, 9, [1, 0])
    await flushPromises()
    expect(ended).toEqual([['failed', media.pastEdge.body]])
    expect(new Set(told.failed)).toEqual(new Set([media.pastEdge.body]))
    expect(told.shown).toEqual([undefined])
    expect(item.removed).toBe(true)
  })

  it('says why a tile can’t be had once its picture is shown, and keeps it', async () => {
    const { zoom, told, refusing, added, full, download } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    const item = added(0)
    await full(0)
    refusing.add(tileOf(0, 12, '3_2'))
    download(0, 12, [3, 2])
    await flushPromises()
    expect(told.failed).toEqual([media.pastEdge.body])
    expect([told.shown.length, item.removed]).toEqual([1, false])
  })

  it('leaves out of OpenSeadragon’s console the tiles of a picture let go, and only those', () => {
    fake.errors.length = 0
    const said = fake.library.console
    said.error('Tile %s failed to load: %s - error: %s', 'tile', '/a.jpg', LET_GO)
    said.error('Tile %s failed to load: %s - error: %s', 'tile', '/b.jpg', 'refused')
    expect(fake.errors).toEqual([
      ['Tile %s failed to load: %s - error: %s', 'tile', '/b.jpg', 'refused'],
    ])
  })

  it('draws a pixel as a square once nearer than one to one, and smoothly when smaller', async () => {
    const { zoom, viewer, told, added, full } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(0)
    // Three times the whole is 1.5 screen pixels a pixel here.
    await full(0)
    expect(viewer.smoothing).toEqual([false])
    viewer.raise('update-viewport')
    expect(viewer.smoothing).toEqual([false])
    // The canvas a layer less than wholly strong is drawn on is told too, once the library has
    // made it.
    viewer.drawer.sketchContext = { imageSmoothingEnabled: false }
    viewer.zoom = 1
    viewer.raise('update-viewport')
    expect(told.views.at(-1)!.scale).toBe(0.5)
    expect(viewer.smoothing).toEqual([false, true])
    expect(viewer.drawer.sketchContext.imageSmoothingEnabled).toBe(true)
    viewer.zoom = 2
    viewer.raise('update-viewport')
    expect(viewer.smoothing).toEqual([false, true, false])
  })

  it('tells no view while its box has no size, as the library’s zoom is then NaN', async () => {
    const { zoom, viewer, told, added, full } = wrapped()
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(0)
    await full(0)
    const views = told.views.length
    viewer.zoom = Number.NaN
    viewer.raise('update-viewport')
    expect(told.views).toHaveLength(views)
    viewer.zoom = 2
    viewer.raise('update-viewport')
    expect(told.views.at(-1)!.scale).toBe(1)
  })

  it('moves by the app’s keys, and lets everything go as it closes', async () => {
    const { zoom, viewer, held, added, download, signalOf } = wrapped()
    zoom.zoomBy(1.5)
    zoom.panBy(80, -40)
    zoom.home()
    // About a point, for the wheel over the shapes' layer (P4.10a′): where it is now.
    zoom.zoomAt(1.2, 30, 50)
    expect(viewer.calls).toEqual([
      ['zoomBy', 1.5],
      ['constrained'],
      ['panBy', 0.8, -0.4],
      ['constrained'],
      ['home'],
      ['pointFromPixel', true],
      ['zoomBy', 1.2, 0.3, 0.5],
      ['constrained'],
    ])
    held.add(tileOf(0, 9))
    zoom.show(layer(0), [], [])
    await flushPromises()
    added(0)
    download(0, 9, [0, 0])
    await flushPromises()
    zoom.close()
    expect(signalOf(tileOf(0, 9)).aborted).toBe(true)
    expect(viewer.destroyed).toBe(true)
  })

  it('lets go the frames read ahead as it closes', async () => {
    const { zoom, held, added, full, signalOf } = wrapped()
    held.add(tileOf(1, 8))
    zoom.show(layer(0), [], [picture(1)])
    await flushPromises()
    added(0)
    await full(0)
    zoom.close()
    expect(signalOf(tileOf(1, 8)).aborted).toBe(true)
  })
})
