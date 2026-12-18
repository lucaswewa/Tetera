// Deep zoom's pictures on the page (P4.08b′, ADR-0042): OpenSeadragon, wrapped. No other file
// imports it (`eslint/layers.js`). A scene is a picture and what lies over it. Another scene is
// loaded behind the one shown, which stays until the tiles for the same view have come; and one
// passed before that is let go, its requests with it, so the server needn't develop it.
import OpenSeadragon from 'openseadragon'
import type { Api } from '../../api/client'
import { dzi, tile, tilePath, type Picture } from '../../api/media'

/** A picture and how strongly it is shown, by a name of its own. */
export interface Layer {
  readonly key: string
  readonly picture: Picture
  readonly opacity: number
}

/** Where the picture is: its top left corner, CSS pixels from the viewer's, and how many of them
 * one of its own pixels spans. */
export interface View {
  readonly x: number
  readonly y: number
  readonly scale: number
}

export interface Size {
  readonly width: number
  readonly height: number
}

/** A box of the picture's pixels: its left, top, right and bottom. */
export interface Box {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

/** What the viewer tells. */
export interface Told {
  view: (view: View) => void
  /** The scene asked for is shown: its picture's size; or it can't be, and nothing is. */
  shown: (size: Size | undefined) => void
  /** A picture couldn't be had, and why. */
  failed: (why: string) => void
  /** The picture was clicked, not dragged, at this pixel of it, drawn `scale` CSS pixels to one
   * (P4.10b). */
  picked: (at: { x: number; y: number }, scale: number) => void
  /** Whether the picture shown has its tiles for the view as it is: sharp, by the library's
   * measure; as it changes, and as a picture is shown (P4.12b, for the app's budgets). */
  sharp: (now: boolean) => void
}

/** A layer as it is had: its tiles' requests end with `stop`. */
interface Sheet {
  opacity: number
  readonly stop: AbortController
  item?: OpenSeadragon.TiledImage
  size?: Size
  /** Once the tiles for the view have come. */
  here: Promise<void>
  /** Whether they have. */
  full: boolean
}

/** A picture, by its layer's key, with what lies over it. */
interface Scene {
  readonly base: string
  readonly sheets: Map<string, Sheet>
}

type Context = CanvasRenderingContext2D

/** Deep Zoom's level at which any picture fits a tile: those under it are the same, smaller. */
const COARSEST = 8

/** How many tiles are asked of the server at once: fewer than the six calls a browser makes of a
 * server, so that a Halt never waits behind them. */
export const AT_ONCE = 4

/** How many tiles OpenSeadragon has on their way at once, and starts a frame drawn. In 6.1.1 a
 * tile is on its way until it is drawn, a frame after it came, so its own limit at `AT_ONCE` asked
 * four tiles a frame: a view never seen came sharp in 160 to 190 ms, though the server made each
 * tile in 2 or 3 ms. At sixteen, 38 to 81 ms (P4.12b); the server is still asked `AT_ONCE` at a
 * time, by the wrapper's turns. */
export const ON_THEIR_WAY = 16

/** Turns at something, `most` at once: `take` waits for one, and `give` passes it on to the next
 * waiting, else frees it. Passed on, not freed and taken again, so that none is taken between. */
export function turns(most: number) {
  let out = 0
  const waiting: (() => void)[] = []
  return {
    take: (): Promise<void> => {
      if (out < most) {
        out++
        return Promise.resolve()
      }
      return new Promise((go) => waiting.push(go))
    },
    give: (): void => {
      const next = waiting.shift()
      if (next === undefined) out--
      else next()
    },
  }
}

/** The least side, CSS pixels, a box looked at is drawn at: one smaller is brought nearer. */
export const SEEN = 64

const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

/** What a tile's job is failed with when its picture has been let go: not a failure. */
export const LET_GO = 'let go'

// OpenSeadragon says in its console, which is the browser's, that each tile it didn't get failed.
// One whose picture was let go didn't; and as it starts the jobs left in its queue, they end at
// once. Its console is given one of its own that leaves those out.
const library = OpenSeadragon as unknown as { console: Console }
const said = library.console
library.console = {
  ...said,
  error: (...args: unknown[]) => {
    if (!args.includes(LET_GO)) said.error(...args)
  },
}

/** A viewer in `element`, without its library's buttons and keys, its way of moving about `still`
 * for one who wants less motion. */
export function openDeepZoom(element: HTMLElement, api: Api, told: Told, still: boolean) {
  const viewer = OpenSeadragon({
    element,
    drawer: 'canvas',
    tabIndex: -1,
    keyboardNavEnabled: false,
    showNavigationControl: false,
    showNavigator: true,
    navigatorPosition: 'TOP_RIGHT',
    navigatorAutoFade: false,
    animationTime: still ? 0 : 0.4,
    imageLoaderLimit: ON_THEIR_WAY,
    // Its default, one tile asked for a frame drawn, takes 0.8 s over the 37 tiles of a view
    // whose frame is developed already; four take 0.2 to 0.3 s (P4.08b′'s notes); as many as
    // are on their way, less again (P4.12b).
    maxTilesPerFrame: ON_THEIR_WAY,
    maxZoomPixelRatio: 16,
    minZoomImageRatio: 0.5,
    visibilityRatio: 0.5,
    gestureSettingsMouse: { clickToZoom: false, dblClickToZoom: true, flickEnabled: false },
  })
  const asking = turns(AT_ONCE)
  let shown: Scene | undefined
  let coming: Scene | undefined
  let ahead: AbortController | undefined

  /** Whether the pictures are drawn smoothly: as the library starts. */
  let smooth = true
  /** Whether the view is the whole picture, as `home` shows it; and whether it was as the
   * viewer's box last changed size. The library keeps a view's width as its box changes, so a
   * whole picture in a box made shorter would lose its top and bottom: it is shown whole again
   * (P4.10b′). */
  let whole = false
  let wasWhole = false
  viewer.addHandler('resize', () => (wasWhole ||= whole))
  const tell = () => {
    if (wasWhole) {
      wasWhole = false
      viewer.viewport.goHome(true)
    }
    const [now, home] = [viewer.viewport.getBounds(true), viewer.viewport.getHomeBounds()]
    const near = (a: number, b: number) => Math.abs(a - b) <= 1e-6 * home.width
    whole = (['x', 'y', 'width', 'height'] as const).every((at) => near(now[at], home[at]))
    const item = shown?.sheets.get(shown.base)?.item
    if (item === undefined) return
    const { x, y } = viewer.viewport.pixelFromPoint(new OpenSeadragon.Point(0, 0), true)
    const scale = item.viewportToImageZoom(viewer.viewport.getZoom(true))
    // A box not yet laid out, of no size, gives the library a zoom of NaN: no view to tell, or
    // what is drawn over it would be drawn nowhere.
    if (![x, y, scale].every(Number.isFinite)) return
    // Brought nearer than one to one, a pixel is drawn as the square it is: a frame's as it was
    // measured, and a label's edge where it is (P4.08b″). Smaller, the tiles are drawn smoothly,
    // as a picture made smaller should be.
    if (scale < 1 !== smooth) {
      smooth = scale < 1
      viewer.drawer.setImageSmoothingEnabled(smooth)
      // The canvas a layer less than wholly strong is drawn on first keeps what it had:
      // OpenSeadragon 6.1.1 sets it only as it makes it or the viewer is resized.
      const { sketchContext } = viewer.drawer as unknown as { sketchContext?: Context | null }
      if (sketchContext) sketchContext.imageSmoothingEnabled = smooth
    }
    seen = { x, y, scale }
    told.view(seen)
  }
  let seen: View | undefined
  viewer.addHandler('update-viewport', tell)
  // A press let go where it was pressed, not a drag: `quick`, by the library's own measure. Its
  // place is the viewer's, as the view's is.
  viewer.addHandler('canvas-click', (event) => {
    const { quick, position } = event as unknown as { quick: boolean; position: View }
    if (!quick || seen === undefined) return
    const { x, y, scale } = seen
    told.picked({ x: (position.x - x) / scale, y: (position.y - y) / scale }, scale)
  })

  /** Has `picture` on its way, unseen. */
  function lay({ picture, opacity }: Layer): Sheet {
    const stop = new AbortController()
    const { signal } = stop
    const load = async () => {
      const { width, height, tileSize, overlap } = await dzi(api, picture, undefined, { signal })
      sheet.size = { width, height }
      await new Promise<void>((resolve, reject) => {
        signal.addEventListener('abort', () => reject(signal.reason as Error), { once: true })
        const source = new OpenSeadragon.TileSource({
          width,
          height,
          tileSize,
          tileOverlap: overlap,
          minLevel: Math.min(COARSEST, Math.ceil(Math.log2(Math.max(width, height)))),
        })
        source.getTileUrl = (level, x, y) => tilePath(picture, level, [x, y])
        // Through the app's own client: a refusal is in the server's words, and one let go ends.
        source.downloadTileStart = (job) => {
          const had = asking
            .take()
            .then(() => api.get(job.src, (response) => response.blob(), { signal }))
            .finally(asking.give)
          had.then(
            (blob) => job.finish(blob, null, 'rasterBlob'),
            (e: unknown) => {
              if (signal.aborted) return job.fail(LET_GO, null)
              job.fail(why(e), null)
              reject(e as Error)
              told.failed(why(e))
            },
          )
        }
        source.downloadTileAbort = () => undefined
        viewer.addTiledImage({
          tileSource: source,
          width: 1,
          opacity: 0,
          preload: true,
          success: (event) => {
            const { item } = event as unknown as { item: OpenSeadragon.TiledImage }
            if (signal.aborted) return viewer.world.removeItem(item)
            sheet.item = item
            item.addHandler('fully-loaded-change', ({ fullyLoaded }) => {
              if (!fullyLoaded) return
              sheet.full = true
              resolve()
            })
          },
        })
      })
    }
    const sheet: Sheet = { opacity, stop, here: Promise.resolve(), full: false }
    sheet.here = load()
    sheet.here.catch((e: unknown) => {
      if (!signal.aborted) told.failed(why(e))
    })
    return sheet
  }

  function drop(sheet: Sheet | undefined): void {
    sheet?.stop.abort()
    if (sheet?.item !== undefined) viewer.world.removeItem(sheet.item)
  }

  /** Adds to `scene` those of `layers` it hasn't, takes away those it has no more, and gives each
   * its strength, seen if the scene is. */
  function settle(scene: Scene, layers: readonly Layer[]): void {
    const wanted = new Set([scene.base, ...layers.map(({ key }) => key)])
    for (const [key, sheet] of scene.sheets) {
      if (wanted.has(key)) continue
      drop(sheet)
      scene.sheets.delete(key)
    }
    for (const layer of layers) {
      const held = scene.sheets.get(layer.key)
      if (held !== undefined) {
        held.opacity = layer.opacity
        if (scene === shown) held.item?.setOpacity(layer.opacity)
        continue
      }
      const sheet = lay(layer)
      scene.sheets.set(layer.key, sheet)
      sheet.here.then(
        () => scene === shown && sheet.item?.setOpacity(sheet.opacity),
        () => undefined,
      )
    }
  }

  return {
    /** Shows `base` with `layers` over it, then has the coarsest tile of each of `next`, so that
     * the server has them ready. */
    show(base: Layer, layers: readonly Layer[], next: readonly Picture[]): void {
      const now = coming ?? shown
      if (now?.base === base.key) return settle(now, layers)
      ahead?.abort()
      for (const sheet of coming?.sheets.values() ?? []) drop(sheet)
      const scene: Scene = { base: base.key, sheets: new Map([[base.key, lay(base)]]) }
      coming = scene
      settle(scene, layers)
      const first = scene.sheets.get(base.key)!
      void Promise.allSettled([...scene.sheets.values()].map(({ here }) => here)).then(() => {
        if (coming !== scene) return
        coming = undefined
        const before = shown
        // One that can't be had isn't left looking like the one before it.
        const had = first.full && first.item !== undefined
        shown = had ? scene : undefined
        for (const { item, opacity } of scene.sheets.values()) item?.setOpacity(opacity)
        for (const sheet of before?.sheets.values() ?? []) drop(sheet)
        told.shown(had ? first.size : undefined)
        if (!had) {
          for (const sheet of scene.sheets.values()) drop(sheet)
          return
        }
        tell()
        // The picture's own, not the viewer's: OpenSeadragon 6.1.1 doesn't weigh its pictures
        // again as one is taken away, and a frame left half drawn would keep it unsharp.
        const item = first.item!
        item.addHandler('fully-loaded-change', ({ fullyLoaded }) => {
          if (scene === shown) told.sharp(fullyLoaded)
        })
        told.sharp(item.getFullyLoaded())
        const stop = new AbortController()
        ahead = stop
        const level = first.item!.source.minLevel
        void (async () => {
          for (const one of next) {
            // One that can't be had leaves the other to be read.
            await tile(api, one, level, [0, 0], undefined, stop).catch(() => undefined)
            if (stop.signal.aborted) return
          }
        })()
      })
    },
    /** Nearer by `by`, or farther for less than 1, about the middle. */
    zoomBy(by: number): void {
      viewer.viewport.zoomBy(by).applyConstraints()
    },
    /** Nearer by `by`, or farther for less than 1, about the point `x` and `y` CSS pixels from
     * the viewer's corner. */
    zoomAt(by: number, x: number, y: number): void {
      const about = viewer.viewport.pointFromPixel(new OpenSeadragon.Point(x, y), true)
      viewer.viewport.zoomBy(by, about).applyConstraints()
    },
    /** Moved by `x` and `y` CSS pixels over the picture. */
    panBy(x: number, y: number): void {
      const by = new OpenSeadragon.Point(x, y)
      viewer.viewport.panBy(viewer.viewport.deltaPointsFromPixels(by)).applyConstraints()
    },
    /** The whole picture. */
    home(): void {
      viewer.viewport.goHome()
    },
    /** `box`, of the picture's pixels, in the middle of the view; brought nearer first if it is
     * drawn smaller than `SEEN` CSS pixels, to that (P4.10b′). */
    look(box: Box): void {
      const item = shown?.sheets.get(shown.base)?.item
      if (item === undefined || seen === undefined) return
      const { left, top, right, bottom } = box
      viewer.viewport.panTo(item.imageToViewportCoordinates((left + right) / 2, (top + bottom) / 2))
      const side = Math.max(right - left, bottom - top, 1)
      if (side * seen.scale < SEEN) viewer.viewport.zoomTo(item.imageToViewportZoom(SEEN / side))
      viewer.viewport.applyConstraints()
    },
    close(): void {
      ahead?.abort()
      for (const scene of [shown, coming]) scene?.sheets.forEach(({ stop }) => stop.abort())
      viewer.destroy()
    },
  }
}
