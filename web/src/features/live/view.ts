// The live view's one transform (P4.05b, ADR-0040): the frame's pixels to the canvas's device
// pixels and back, as a scale, device pixels a frame pixel, and the frame's point at the canvas's
// centre. Zoom, pan, fit and one to one each make a new view; what is asked of the server, and
// where each frame is drawn, come from it. The page's CSS pixels are the device pixels over the
// page's pixel ratio.

/** A width and a height. */
export interface Size {
  readonly width: number
  readonly height: number
}

/** A point. */
export interface Point {
  readonly x: number
  readonly y: number
}

/** A rectangle: its top-left corner, and its size. */
export interface Box extends Point, Size {}

/** How the frame is shown on the canvas. */
export interface View {
  /** The whole frame, its pixels. */
  readonly frame: Size
  /** The canvas, device pixels. */
  readonly canvas: Size
  /** Device pixels a frame pixel: 1 is one to one. */
  readonly scale: number
  /** The frame's point at the canvas's centre. */
  readonly centre: Point
  /** Whether it is fitted, and stays fitted as the canvas changes. */
  readonly fitted: boolean
}

/** The closest the view goes: a frame pixel 16 device pixels across. */
export const MOST = 16

/** A notch of the wheel, or a key's step. */
export const STEP = 1.25

/** The least region the server takes, pixels each way. */
const LEAST = 16

/** The scale at which the whole frame fits the canvas. */
export function fitScale(frame: Size, canvas: Size): number {
  return Math.min(canvas.width / frame.width, canvas.height / frame.height)
}

/** The whole frame, fitted to the canvas and centred. */
export function fitted(frame: Size, canvas: Size): View {
  const centre = { x: frame.width / 2, y: frame.height / 2 }
  return { frame, canvas, scale: fitScale(frame, canvas), centre, fitted: true }
}

/** Where the frame's point `at` is on the canvas, device pixels. */
export function toDevice(view: View, at: Point): Point {
  return {
    x: (at.x - view.centre.x) * view.scale + view.canvas.width / 2,
    y: (at.y - view.centre.y) * view.scale + view.canvas.height / 2,
  }
}

/** The frame's point under the canvas's device pixel `at`. */
export function toFrame(view: View, at: Point): Point {
  return {
    x: (at.x - view.canvas.width / 2) / view.scale + view.centre.x,
    y: (at.y - view.canvas.height / 2) / view.scale + view.centre.y,
  }
}

/** `view` held to its frame: no further out than fitted, and panned no further than the frame's
 * edges, or centred along an axis the canvas shows whole. `zoomed` holds it to `MOST`. */
export function held(view: View): View {
  const { scale } = view
  if (scale <= fitScale(view.frame, view.canvas) * (1 + 1e-9))
    return fitted(view.frame, view.canvas)
  const along = (centre: number, frame: number, canvas: number) => {
    const half = canvas / 2 / scale
    return 2 * half >= frame ? frame / 2 : Math.min(Math.max(centre, half), frame - half)
  }
  const centre = {
    x: along(view.centre.x, view.frame.width, view.canvas.width),
    y: along(view.centre.y, view.frame.height, view.canvas.height),
  }
  return { ...view, scale, centre, fitted: false }
}

/** `view` zoomed by `factor` about the canvas's device pixel `about`, which stays over the same
 * point of the frame, as far as the view is held; no closer than `MOST`. */
export function zoomed(view: View, factor: number, about: Point): View {
  const under = toFrame(view, about)
  const scale = Math.min(view.scale * factor, MOST)
  const centre = {
    x: under.x - (about.x - view.canvas.width / 2) / scale,
    y: under.y - (about.y - view.canvas.height / 2) / scale,
  }
  return held({ ...view, scale, centre })
}

/** `view` zoomed by `factor` about the canvas's centre. */
export function zoomedAtCentre(view: View, factor: number): View {
  return zoomed(view, factor, { x: view.canvas.width / 2, y: view.canvas.height / 2 })
}

/** `view` with the frame moved `dx`, `dy` device pixels on the canvas. */
export function panned(view: View, dx: number, dy: number): View {
  if (view.fitted) return view
  const centre = { x: view.centre.x - dx / view.scale, y: view.centre.y - dy / view.scale }
  return held({ ...view, centre })
}

/** `view` at one frame pixel a device pixel, about the canvas's centre. */
export function oneToOne(view: View): View {
  return zoomedAtCentre(view, 1 / view.scale)
}

/** `view` on a canvas of another size: fitted again if it was, or else held. */
export function resized(view: View, canvas: Size): View {
  if (canvas.width === view.canvas.width && canvas.height === view.canvas.height) return view
  return view.fitted ? fitted(view.frame, canvas) : held({ ...view, canvas })
}

/** The region of the frame the view shows, in whole pixels, at least 16 each way, to ask the
 * server for; `undefined` when that is the whole frame. */
export function shown(view: View): Box | undefined {
  const along = (centre: number, frame: number, canvas: number) => {
    const half = canvas / 2 / view.scale
    let start = Math.max(0, Math.floor(centre - half + 1e-6))
    let end = Math.min(frame, Math.ceil(centre + half - 1e-6))
    if (end - start < LEAST) {
      start = Math.max(0, Math.min(start, frame - LEAST))
      end = Math.min(frame, start + LEAST)
    }
    return [start, end - start] as const
  }
  const [x, width] = along(view.centre.x, view.frame.width, view.canvas.width)
  const [y, height] = along(view.centre.y, view.frame.height, view.canvas.height)
  if (width === view.frame.width && height === view.frame.height) return undefined
  return { x, y, width, height }
}

/** Where an image goes on the canvas: the part of it drawn, its pixels, and where, the canvas's
 * whole device pixels; smoothed, or its pixels drawn as squares past one to one. */
export interface Placing {
  readonly source: Box
  readonly target: Box
  readonly smooth: boolean
}

/** Where an `image` showing `region` of the frame goes through `view`: the part of it on the
 * canvas, or `undefined` when none of it is. */
export function placing(view: View, image: Size, region: Box): Placing | undefined {
  const from = toDevice(view, region)
  const to = toDevice(view, { x: region.x + region.width, y: region.y + region.height })
  const along = (start: number, end: number, canvas: number, pixels: number) => {
    const first = Math.max(0, Math.round(start))
    const last = Math.min(canvas, Math.round(end))
    const per = pixels / (end - start)
    return {
      at: first,
      size: last - first,
      from: (first - start) * per,
      length: (last - first) * per,
    }
  }
  const x = along(from.x, to.x, view.canvas.width, image.width)
  const y = along(from.y, to.y, view.canvas.height, image.height)
  if (x.size <= 0 || y.size <= 0) return undefined
  return {
    source: { x: x.from, y: y.from, width: x.length, height: y.length },
    target: { x: x.at, y: y.at, width: x.size, height: y.size },
    smooth: view.scale <= 1,
  }
}
