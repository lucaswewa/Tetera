// The outlines a node found in a frame (P4.10b, W7.6): an annotations artifact's shapes, as the
// store writes them, read from its file; those in the view, the one under a point, how many there
// are to a mm², and their drawing on a canvas, culled to the view. No Vue in it.

/** A frame's point, pixels. */
export type Point = readonly [number, number]

/** A box of the frame, pixels: its left, top, right and bottom. */
export interface Box {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

/** Where the frame is drawn: its top left corner's place, CSS pixels, and CSS pixels to one of
 * its pixels; the viewer's `View`. */
export interface View {
  readonly x: number
  readonly y: number
  readonly scale: number
}

/** An outline: its label, its points, whether it is closed, and its box. */
export interface Outline {
  readonly label: string
  readonly points: readonly Point[]
  readonly closed: boolean
  readonly box: Box
}

/** An annotations artifact's file: the frame's size, and its outlines. */
export interface Outlines {
  readonly width: number
  readonly height: number
  readonly outlines: readonly Outline[]
}

/** Where a shape is, as the store writes it (`kinds::Place`). */
type Place =
  | { shape: 'point'; x: number; y: number }
  | { shape: 'line' | 'polygon'; points: [number, number][] }
  | { shape: 'box'; x: number; y: number; width: number; height: number }

/** `place`'s points, and whether they close. */
function pointsOf(place: Place): { points: Point[]; closed: boolean } {
  switch (place.shape) {
    case 'point':
      return { points: [[place.x, place.y]], closed: false }
    case 'line':
      return { points: place.points, closed: false }
    case 'polygon':
      return { points: place.points, closed: true }
    case 'box': {
      const { x, y, width, height } = place
      const [right, bottom] = [x + width, y + height]
      const points: Point[] = [
        [x, y],
        [right, y],
        [right, bottom],
        [x, bottom],
      ]
      return { points, closed: true }
    }
    default:
      throw new Error(`a shape of an unknown kind: ${JSON.stringify(place)}`)
  }
}

/** The box that holds `points`. */
function boxOf(points: readonly Point[]): Box {
  const xs = points.map(([x]) => x)
  const ys = points.map(([, y]) => y)
  return {
    left: Math.min(...xs),
    top: Math.min(...ys),
    right: Math.max(...xs),
    bottom: Math.max(...ys),
  }
}

/** The outlines in `json`, an annotations artifact's file as the store writes it
 * (`annotations.json`): `{width, height, shapes}`. Refused, as an `Error`, for what isn't one. */
export function readOutlines(json: unknown): Outlines {
  const { width, height, shapes } = (json ?? {}) as Record<string, unknown>
  if (typeof width !== 'number' || typeof height !== 'number' || !Array.isArray(shapes)) {
    throw new Error('not an annotations file: it has no width, height and shapes')
  }
  const outlines = (shapes as { at: Place; label?: string }[]).map(({ at, label }) => {
    const { points, closed } = pointsOf(at)
    return { label: label ?? '', points, closed, box: boxOf(points) }
  })
  return { width, height, outlines }
}

/** What of the frame `view` shows in an element `width` by `height` CSS pixels. */
export const seen = ({ x, y, scale }: View, width: number, height: number): Box => ({
  left: -x / scale,
  top: -y / scale,
  right: (width - x) / scale,
  bottom: (height - y) / scale,
})

/** Whether boxes `a` and `b` meet. */
const meet = (a: Box, b: Box) =>
  a.left <= b.right && b.left <= a.right && a.top <= b.bottom && b.top <= a.bottom

/** Those of `outlines` that lie in `box`, wholly or in part, as their indices. */
export const within = (outlines: readonly Outline[], box: Box): number[] =>
  outlines.flatMap((one, k) => (meet(one.box, box) ? [k] : []))

/** Whether `point` is inside the polygon `points`, by the crossings of a ray to its right. */
function inside(points: readonly Point[], [x, y]: Point): boolean {
  let crossed = false
  for (let k = 0, j = points.length - 1; k < points.length; j = k++) {
    const [xk, yk] = points[k]!
    const [xj, yj] = points[j]!
    if (yk > y !== yj > y && x < ((xj - xk) * (y - yk)) / (yj - yk) + xk) crossed = !crossed
  }
  return crossed
}

/** How far `point` is from the segment from `a` to `b`. */
function apart([x, y]: Point, [ax, ay]: Point, [bx, by]: Point): number {
  const [dx, dy] = [bx - ax, by - ay]
  const along = dx === 0 && dy === 0 ? 0 : ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)
  const t = Math.min(1, Math.max(0, along))
  return Math.hypot(x - (ax + t * dx), y - (ay + t * dy))
}

/** The outline under `point`, its index: inside one that closes, or within `near` pixels of one
 * that doesn't. The last, drawn on top, if several are. */
export function under(
  outlines: readonly Outline[],
  point: Point,
  near: number,
): number | undefined {
  for (let k = outlines.length - 1; k >= 0; k--) {
    const { points, closed } = outlines[k]!
    if (closed) {
      if (inside(points, point)) return k
      continue
    }
    const to = points.map((one, j) => apart(point, one, points[j + 1] ?? one))
    if (Math.min(...to) <= near) return k
  }
  return undefined
}

/** How many outlines there are, and to a mm² if a pixel's size is known. */
export interface Density {
  readonly count: number
  readonly perMm2?: number
}

/** How many of `outlines` have their middle in the part of `box` within a frame `width` by
 * `height` pixels, and how many that is to a mm² of it, a pixel's side being `pixelUm`. */
export function density(
  outlines: readonly Outline[],
  box: Box,
  { width, height }: { width: number; height: number },
  pixelUm: number | undefined,
): Density {
  const left = Math.max(0, box.left)
  const top = Math.max(0, box.top)
  const right = Math.min(width, box.right)
  const bottom = Math.min(height, box.bottom)
  const count = outlines.filter((one) => {
    const x = (one.box.left + one.box.right) / 2
    const y = (one.box.top + one.box.bottom) / 2
    return x >= left && x < right && y >= top && y < bottom
  }).length
  const pixels = Math.max(0, right - left) * Math.max(0, bottom - top)
  if (pixelUm === undefined || pixels === 0) return { count }
  return { count, perMm2: count / (pixels * (pixelUm / 1_000) ** 2) }
}

/** What drawing outlines asks of a canvas's context. */
export type Pen = Pick<
  CanvasRenderingContext2D,
  | 'beginPath'
  | 'moveTo'
  | 'lineTo'
  | 'closePath'
  | 'rect'
  | 'stroke'
  | 'strokeText'
  | 'fillText'
  | 'clearRect'
  | 'lineWidth'
  | 'lineJoin'
  | 'strokeStyle'
  | 'fillStyle'
  | 'font'
  | 'textBaseline'
>

/** The colours and the font they are drawn in, from the page's tokens. */
export interface Ink {
  readonly line: string
  readonly halo: string
  readonly chosen: string
  readonly font: string
}

/** The side, CSS pixels, below which an outline is drawn as a dot; and from which it is labelled. */
export const DOT = 3
export const LABELLED = 24
/** How far apart, CSS pixels, the points drawn of an outline are at least: nearer ones are passed
 * over, as a screen's pixel can't show them, and each costs the drawing. */
export const APART = 2

/** A set of outlines to draw, and the one chosen of it, if one is. */
export interface Drawn {
  readonly outlines: readonly Outline[]
  readonly chosen?: number
}

/** Draws on `pen`, an element `width` by `height` CSS pixels, the outlines of `sets` that lie in
 * `view`: a light line on a dark halo, as the shapes drawn by hand are, those too small to see as
 * dots, and those large enough labelled; the one chosen of each set in the chosen colour. Gives
 * how many it drew. */
export function draw(
  pen: Pen,
  sets: readonly Drawn[],
  view: View,
  [width, height]: Point,
  ink: Ink,
): number {
  pen.clearRect(0, 0, width, height)
  const box = seen(view, width, height)
  const { x, y, scale } = view
  const at = ([px, py]: Point) => [x + px * scale, y + py * scale] as const
  const trace = (one: Outline) => {
    const { left, top, right, bottom } = one.box
    if ((right - left) * scale < DOT && (bottom - top) * scale < DOT) {
      const [cx, cy] = at([(left + right) / 2, (top + bottom) / 2])
      pen.rect(cx - 1, cy - 1, 2, 2)
      return
    }
    let [lx, ly] = at(one.points[0]!)
    pen.moveTo(lx, ly)
    const end = one.points.length - 1
    one.points.forEach((point, k) => {
      const [px, py] = at(point)
      // The last is drawn, so that a line ends where it does.
      if (k === 0 || (k < end && Math.abs(px - lx) < APART && Math.abs(py - ly) < APART)) return
      pen.lineTo(px, py)
      ;[lx, ly] = [px, py]
    })
    if (one.closed) pen.closePath()
  }
  const stroke = (colour: string, line: number) => {
    pen.lineWidth = line + 2
    pen.strokeStyle = ink.halo
    pen.stroke()
    pen.lineWidth = line
    pen.strokeStyle = colour
    pen.stroke()
  }
  const shown = sets.map(({ outlines }) => within(outlines, box))
  sets.forEach(({ outlines }, s) =>
    shown[s]!.forEach((k) => {
      pen.beginPath()
      trace(outlines[k]!)
      stroke(ink.line, 1)
    }),
  )
  pen.font = ink.font
  pen.textBaseline = 'bottom'
  for (const [s, { outlines }] of sets.entries()) {
    for (const k of shown[s]!) {
      const { label, box: around } = outlines[k]!
      if (label === '' || (around.right - around.left) * scale < LABELLED) continue
      const [lx, ly] = at([around.left, around.top])
      pen.lineWidth = 3
      pen.strokeStyle = ink.halo
      pen.strokeText(label, lx, ly - 2)
      pen.fillStyle = ink.line
      pen.fillText(label, lx, ly - 2)
    }
  }
  for (const [s, { outlines, chosen }] of sets.entries()) {
    if (chosen === undefined || !shown[s]!.includes(chosen)) continue
    pen.beginPath()
    trace(outlines[chosen]!)
    stroke(ink.chosen, 2.5)
  }
  return shown.reduce((all, some) => all + some.length, 0)
}
