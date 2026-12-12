/**
 * A scan's plan as its map draws it (P4.07a′), in the stage's µm, +x right and +y down, as the
 * live view and a stitched mosaic lie. A plan holds up to 100,000 positions, so its tiles are one
 * path and the way between them another, not an element each. Pure, so a test reads it.
 */
import type { Plan } from './form'

/** A rectangle of the stage's travel, µm. */
export interface Box {
  x: number
  y: number
  width: number
  height: number
}

/** The most tiles drawn each with its outline, and the way between them: more are under 10 pixels
 * across in a window of 1440 × 900, where the lines run together, so their area is drawn. */
export const MOST_OUTLINED = 5_000

/** A place, to a hundredth of a µm: finer than any stage steps, and short in a path. */
const short = (value: number) => Math.round(value * 100) / 100

/** The least and the most of `values`. */
export function ends(values: Iterable<number>): [number, number] {
  let [least, most] = [Infinity, -Infinity]
  for (const value of values) {
    least = Math.min(least, value)
    most = Math.max(most, value)
  }
  return [least, most]
}

/** What an area's plan covers: every tile's field about its place. */
export function covered({ positions, field: [width = 0, height = 0] }: Plan): Box {
  const [left, right] = ends(positions.map((p) => p.x))
  const [top, bottom] = ends(positions.map((p) => p.y))
  return {
    x: left - width / 2,
    y: top - height / 2,
    width: right - left + width,
    height: bottom - top + height,
  }
}

/** `box` with a `margin` all round, µm, as an SVG's `viewBox`. */
export function viewBox({ x, y, width, height }: Box, margin = 0): string {
  return [x - margin, y - margin, width + 2 * margin, height + 2 * margin].map(short).join(' ')
}

/** The tiles, each its field's rectangle about its place, in the plan's order; or those of them
 * from `from` to before `to`, counted from 0. */
export function tilesPath(
  { positions, field: [width = 0, height = 0] }: Plan,
  from = 0,
  to = positions.length,
): string {
  const [w, h] = [short(width), short(height)]
  return positions
    .slice(from, to)
    .map((p) => `M${short(p.x - width / 2)} ${short(p.y - height / 2)}h${w}v${h}h${-w}z`)
    .join('')
}

/** The stage's way from tile to tile, in the plan's order. */
export function routePath({ positions }: Plan): string {
  return positions.map((p, i) => `${i === 0 ? 'M' : 'L'}${short(p.x)} ${short(p.y)}`).join('')
}

/** A z pattern's ruler, +z up, µm: from its lowest plane to its highest, or a step about a lone
 * one. */
export interface Ruler {
  foot: number
  top: number
  /** How far down the ruler `z` is, 0 at its top to 1 at its foot; beyond them, off it. */
  down: (z: number) => number
}

export function ruler({ positions, pattern }: Plan): Ruler {
  const [least, most] = ends(positions.map((p) => p.z))
  const step = 'step' in pattern ? pattern.step : 1
  const spare = most > least ? 0 : step / 2
  const [foot, top] = [least - spare, most + spare]
  return { foot, top, down: (z) => (top - z) / (top - foot) }
}

/** A z pattern's planes from `from` to before `to`, each a line across a drawing 100 wide and
 * 1000 high. */
export function planesPath({ positions }: Plan, { down }: Ruler, from = 0, to = positions.length) {
  return positions
    .slice(from, to)
    .map((p) => `M0 ${Number((down(p.z) * 1_000).toFixed(3))}H100`)
    .join('')
}
