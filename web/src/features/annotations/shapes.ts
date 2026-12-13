/**
 * The shapes' model (P4.10a, ADR-0044): a shape's length and area, in pixels and in µm from the
 * dataset's pixel, as the `workspace` Thing measures them, for the tools to show as a shape is
 * drawn; and whether a point is in one. In a frame's pixels from its top left corner.
 *
 * - **Its length:** a line's, or a polygon's or a box's perimeter, closed from the last point
 *   to the first; none for a point.
 * - **Its area:** a polygon's or a box's, by the shoelace formula, either way round; none for a
 *   point or a line.
 */
import type { Input } from '../../api/actions'

/** A shape, as the server keeps it. */
export type Shape = Input<'/workspace/save_annotations'>['shapes'][number]
/** Where a shape is. */
export type Place = Shape['at']
/** A point, its x and y. */
export type Point = readonly [number, number]

/** A shape's measures that the browser makes. */
export interface Measures {
  lengthPx: number | null
  lengthUm: number | null
  areaPx: number | null
  areaUm2: number | null
}

/** `place`'s points, and whether it is closed. */
export function outline(place: Place): { points: Point[]; closed: boolean } {
  switch (place.shape) {
    case 'point':
      return { points: [[place.x, place.y]], closed: false }
    case 'line':
      return { points: place.points.map(([x, y]) => [x!, y!]), closed: false }
    case 'polygon':
      return { points: place.points.map(([x, y]) => [x!, y!]), closed: true }
    case 'box': {
      const { x, y } = place
      const [r, b] = [x + place.width, y + place.height]
      const points: Point[] = [
        [x, y],
        [r, y],
        [r, b],
        [x, b],
      ]
      return { points, closed: true }
    }
  }
}

/** The length along `points`, closed or not. */
export function length(points: readonly Point[], closed: boolean): number {
  const segment = (a: Point, b: Point) => Math.hypot(b[0] - a[0], b[1] - a[1])
  let sum = 0
  for (let i = 1; i < points.length; i++) sum += segment(points[i - 1]!, points[i]!)
  if (closed && points.length > 0) sum += segment(points.at(-1)!, points[0]!)
  return sum
}

/** The area within `points`, closed, by the shoelace formula, either way round. */
export function area(points: readonly Point[]): number {
  let twice = 0
  points.forEach(([x0, y0], i) => {
    const [x1, y1] = points[(i + 1) % points.length]!
    twice += x0 * y1 - x1 * y0
  })
  return Math.abs(twice) / 2
}

/** Whether `point` is within `place`: by the crossings of a ray to its right; never in a point
 *  or a line. */
export function inside(place: Place, [x, y]: Point): boolean {
  const { points, closed } = outline(place)
  if (!closed) return false
  let within = false
  points.forEach(([xi, yi], i) => {
    const [xj, yj] = points[(i + points.length - 1) % points.length]!
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) within = !within
  })
  return within
}

/** `place`'s measures, a pixel `pixelUm` µm across. */
export function measures(place: Place, pixelUm: number): Measures {
  const { points, closed } = outline(place)
  const lengthPx = place.shape === 'point' ? null : length(points, closed)
  const areaPx = closed ? area(points) : null
  return {
    lengthPx,
    lengthUm: lengthPx === null ? null : lengthPx * pixelUm,
    areaPx,
    areaUm2: areaPx === null ? null : areaPx * pixelUm * pixelUm,
  }
}
