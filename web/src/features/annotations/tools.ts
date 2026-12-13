/**
 * The tools' model (P4.10a′): the shape each tool makes of the points it is given, and a shape
 * moved, a vertex of it moved, or nudged, each kept within its frame. In a frame's pixels from its
 * top left corner, as the shapes are kept; the page's points are CSS pixels from the picture's
 * box, and `toFrame` and `toScreen` go between them as the picture is placed.
 *
 * - **A point** is made of one point; **a line** of two that differ; **a box** of two opposite
 *   corners, neither its width nor its height none; **a polygon** of three or more, its area not
 *   none.
 * - **Moved,** a shape goes as far as it is moved, or as far as its frame lets the whole of it.
 */
import { area, outline, type Place, type Point } from './shapes'

/** A tool: choosing a shape, or drawing one of a kind. */
export type Tool = 'select' | Place['shape']
/** A tool that draws. */
export type Drawer = Exclude<Tool, 'select'>

/** The tools, in the order they are offered. */
export const TOOLS: readonly Tool[] = ['select', 'point', 'line', 'polygon', 'box']

/** Where the picture is: its top left corner, CSS pixels from the box's, and how many of them one
 * of its pixels spans. */
export interface View {
  readonly x: number
  readonly y: number
  readonly scale: number
}

/** A frame's size, in its pixels. */
export interface Size {
  readonly width: number
  readonly height: number
}

/** The frame's point at `point` in the box. */
export const toFrame = (view: View, [x, y]: Point): Point => [
  (x - view.x) / view.scale,
  (y - view.y) / view.scale,
]

/** The box's point at the frame's `point`. */
export const toScreen = (view: View, [x, y]: Point): Point => [
  view.x + x * view.scale,
  view.y + y * view.scale,
]

const clamp = (value: number, least: number, most: number) => Math.min(most, Math.max(least, value))

/** The point of a frame of `size` nearest `point`. */
export const within = ([x, y]: Point, { width, height }: Size): Point => [
  clamp(x, 0, width),
  clamp(y, 0, height),
]

/** How far apart two points are. */
export const apart = (a: Point, b: Point): number => Math.hypot(b[0] - a[0], b[1] - a[1])

const same = (a: Point, b: Point) => a[0] === b[0] && a[1] === b[1]

/** How many points `tool` takes to make its shape by itself; a polygon is ended. */
export const TAKES: Readonly<Record<Drawer, number>> = {
  point: 1,
  line: 2,
  box: 2,
  polygon: Infinity,
}

/** The shape `tool` makes of `points`, if they make one. */
export function made(tool: Drawer, points: readonly Point[]): Place | undefined {
  const copy = () => points.map(([x, y]) => [x, y])
  switch (tool) {
    case 'point': {
      const first = points[0]
      return first === undefined ? undefined : { shape: 'point', x: first[0], y: first[1] }
    }
    case 'line': {
      const [a, b] = points
      return a === undefined || b === undefined || same(a, b)
        ? undefined
        : { shape: 'line', points: copy() }
    }
    // Fewer than three points have no area.
    case 'polygon':
      return area(points) > 0 ? { shape: 'polygon', points: copy() } : undefined
    case 'box': {
      const [a, b] = points
      if (a === undefined || b === undefined || a[0] === b[0] || a[1] === b[1]) return undefined
      const [x, y] = [Math.min(a[0], b[0]), Math.min(a[1], b[1])]
      return { shape: 'box', x, y, width: Math.abs(b[0] - a[0]), height: Math.abs(b[1] - a[1]) }
    }
  }
}

/** The handles a shape is reshaped by: its points, or a box's corners from its top left, clockwise. */
export const vertices = (place: Place): Point[] => outline(place).points

/** The least and the most of `place`'s x and of its y. */
export function bounds(place: Place): { left: number; top: number; right: number; bottom: number } {
  const points = vertices(place)
  const xs = points.map(([x]) => x)
  const ys = points.map(([, y]) => y)
  return {
    left: Math.min(...xs),
    top: Math.min(...ys),
    right: Math.max(...xs),
    bottom: Math.max(...ys),
  }
}

/** `place` moved by `by`, or as far that way as a frame of `size` lets the whole of it. */
export function moved(place: Place, [dx, dy]: Point, size: Size): Place {
  const { left, top, right, bottom } = bounds(place)
  const x = clamp(dx, -left, size.width - right)
  const y = clamp(dy, -top, size.height - bottom)
  switch (place.shape) {
    case 'point':
    case 'box':
      return { ...place, x: place.x + x, y: place.y + y }
    case 'line':
    case 'polygon':
      return { ...place, points: place.points.map(([px, py]) => [px! + x, py! + y]) }
  }
}

/** `place` with its vertex `k`, as `vertices` numbers them, at `to`; unchanged if the shape it
 * would be isn't one. A box keeps the corner opposite. */
export function withVertex(place: Place, k: number, to: Point): Place {
  switch (place.shape) {
    case 'point':
      return { ...place, x: to[0], y: to[1] }
    case 'box': {
      const opposite = vertices(place)[(k + 2) % 4]!
      return made('box', [opposite, to]) ?? place
    }
    case 'line':
    case 'polygon': {
      const points = vertices(place).map((p, j) => (j === k ? to : p))
      return made(place.shape, points) ?? place
    }
  }
}
