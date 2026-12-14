// A volume's slices, and the box that clips it (P4.10c′, ADR-0042), with no VTK.js in them.
//
// The three slices go through one point, kept in the finest level's voxels so that it stays where
// it is as the slices' level changes. Each is the plane across one axis at that point, read
// through the slice route. They are laid out as a stack's views are: from above (across z), with
// the view along x to its right, z across and y down, so that its y lies along the first's, and
// the view along y under it, x across and z down. Each is drawn at its µm, the depth stretched
// where a thin stack would leave the side views too thin to see or to click.
import type { Triple, VolumeLevel, Voxels } from '../../api/media'
import { levelFor } from './level'
import { colours, type Preset } from './presets'

export const AXES = ['x', 'y', 'z'] as const
export type Axis = (typeof AXES)[number]

/** A slice's view: the axis across it, and the axis down it. */
export const VIEWS: Record<Axis, { across: Axis; down: Axis }> = {
  z: { across: 'x', down: 'y' },
  x: { across: 'z', down: 'y' },
  y: { across: 'x', down: 'z' },
}

/** An axis's place in a triple. */
export const indexOf = (axis: Axis) => AXES.indexOf(axis) as 0 | 1 | 2

/** The middle of a volume whose finest level is `finest`, in its voxels. */
export const middleOf = ({ size }: VolumeLevel): Triple => size.map((n) => n / 2) as Triple

/** The plane across `axis` that `point`, in the finest level's voxels, lies in, at `level`. */
export function planeOf(point: Triple, level: VolumeLevel, axis: Axis): number {
  const k = indexOf(axis)
  const plane = Math.floor(point[k] / level.scale[k])
  return Math.min(Math.max(plane, 0), level.size[k] - 1)
}

/** `point` moved to the middle of the planes `to` at `level`, along the axes they name. */
export function moved(
  point: Triple,
  level: VolumeLevel,
  to: Partial<Record<Axis, number>>,
): Triple {
  const out: Triple = [...point]
  for (const axis of AXES) {
    const plane = to[axis]
    if (plane === undefined) continue
    const k = indexOf(axis)
    out[k] = (Math.min(Math.max(plane, 0), level.size[k] - 1) + 0.5) * level.scale[k]
  }
  return out
}

/** The slices' level: the finest whose every side fits in `pixels` device pixels, however many
 * voxels it holds, as a slice is only one plane of them. */
export const sliceLevelFor = (levels: readonly VolumeLevel[], pixels: number) =>
  levelFor(levels, pixels, Infinity)

/** A box on the page, CSS pixels. */
export interface Size {
  readonly width: number
  readonly height: number
}

/** The three slices laid out in a box: each one's size, CSS pixels, and how much the depth is
 * stretched. */
export interface Layout {
  readonly stretch: number
  readonly views: Record<Axis, Size>
}

/** The least a side view's depth is drawn at: a quarter of the top view's shorter side. */
export const LEAST_DEPTH = 1 / 4

/** How the slices of a volume `um` across, down and deep are laid out in `box`, `gap` between
 * them. */
export function layoutOf([x, y, z]: Triple, box: Size, gap: number): Layout {
  const stretch = Math.max(1, (Math.min(x, y) * LEAST_DEPTH) / z)
  const deep = z * stretch
  const scale = Math.max(
    0,
    Math.min((box.width - gap) / (x + deep), (box.height - gap) / (y + deep)),
  )
  return {
    stretch,
    views: {
      z: { width: x * scale, height: y * scale },
      x: { width: deep * scale, height: y * scale },
      y: { width: x * scale, height: deep * scale },
    },
  }
}

/** A colour for each of the 256 values of an 8-bit slice, red, green and blue: `preset`'s across
 * 0 to 255, so that grey leaves each as it is. */
export function lookupOf(preset: Preset): Uint8Array {
  const stops = colours(preset, [0, 255])
  const out = new Uint8Array(256 * 3)
  for (let value = 0; value < 256; value++) {
    // The stops either side, the first two for 0: a preset's stops are at different places.
    const after = Math.max(
      stops.findIndex(([at]) => at >= value),
      1,
    )
    const [lo, hi] = [stops[after - 1]!, stops[after]!]
    const t = (value - lo[0]) / (hi[0] - lo[0])
    for (let c = 1; c <= 3; c++) {
      out[value * 3 + c - 1] = Math.round((lo[c]! + t * (hi[c]! - lo[c]!)) * 255)
    }
  }
  return out
}

/** A slice's pixels, red, green, blue and alpha, as its view across `axis` shows them: `width`
 * of the axis across it, `height` of the one down it. One value a voxel goes through `lookup`;
 * a colour voxel is its own. */
export function pixelsOf(
  slice: Voxels,
  axis: Axis,
  lookup: Uint8Array,
): { width: number; height: number; pixels: Uint8ClampedArray } {
  const { size, channels } = slice.header
  const { across, down } = VIEWS[axis]
  const [width, height] = [size[indexOf(across)], size[indexOf(down)]]
  const pixels = new Uint8ClampedArray(width * height * 4)
  const at: Triple = [0, 0, 0]
  for (let v = 0; v < height; v++) {
    for (let u = 0; u < width; u++) {
      at[indexOf(across)] = u
      at[indexOf(down)] = v
      const from = ((at[2] * size[1] + at[1]) * size[0] + at[0]) * channels
      const to = (v * width + u) * 4
      if (channels === 3) {
        pixels[to] = slice.samples[from]!
        pixels[to + 1] = slice.samples[from + 1]!
        pixels[to + 2] = slice.samples[from + 2]!
      } else {
        const value = slice.samples[from]! * 3
        pixels[to] = lookup[value]!
        pixels[to + 1] = lookup[value + 1]!
        pixels[to + 2] = lookup[value + 2]!
      }
      pixels[to + 3] = 255
    }
  }
  return { width, height, pixels }
}

/** A box within the volume: each side's place, from 0 to 1 along its axis. */
export interface Box {
  readonly from: Triple
  readonly to: Triple
}

export const WHOLE: Box = { from: [0, 0, 0], to: [1, 1, 1] }

/** A plane that clips: a point on it, and its normal, toward what it keeps. */
export interface Plane {
  readonly origin: Triple
  readonly normal: Triple
}

/** The planes that clip a volume of `bounds`, its least and most along x, then y, then z, to
 * `box`: one for each side moved in from the volume's edge. */
export function planesOf(box: Box, bounds: readonly number[]): Plane[] {
  const planes: Plane[] = []
  for (const k of [0, 1, 2] as const) {
    const [least, most] = [bounds[2 * k]!, bounds[2 * k + 1]!]
    const along = (f: number) => least + f * (most - least)
    const point = (f: number) => [0, 1, 2].map((j) => (j === k ? along(f) : 0)) as Triple
    const normal = (sign: number) => [0, 1, 2].map((j) => (j === k ? sign : 0)) as Triple
    if (box.from[k] > 0) planes.push({ origin: point(box.from[k]), normal: normal(1) })
    if (box.to[k] < 1) planes.push({ origin: point(box.to[k]), normal: normal(-1) })
  }
  return planes
}

/** Whether this browser can draw in WebGL2, as VTK.js needs: a context made, and let go. */
export function hasWebgl2(make: () => HTMLCanvasElement = () => document.createElement('canvas')) {
  const gl = make().getContext('webgl2')
  if (gl === null) return false
  gl.getExtension('WEBGL_lose_context')?.loseContext()
  return true
}
