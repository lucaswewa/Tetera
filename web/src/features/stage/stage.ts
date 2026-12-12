/**
 * The stage as its panel shows it (P4.06b): its axes, each axis's travel, a coordinate's places
 * by the stage's resolution, and the range of the speed of moves that name none; and the pad's
 * steps, and a jog's speed (P4.06b′); and a way as the image shows it, once the pixel size is
 * calibrated (P4.06c″).
 */
import type { Matrix } from '../../api/calibration'
import type { components } from '../../api/schema'
import type { Way } from './keys'

export type Capabilities = components['schemas']['stage_capabilities_value']
export type Position = components['schemas']['stage_position_value']
export type State = components['schemas']['stage_state_value']
export type Axis = 'x' | 'y' | 'z'

/** A range, µm or µm/s. */
export interface Range {
  min: number
  max: number
}

/** The stage's axes, in the order shown. */
export const AXES: readonly Axis[] = ['x', 'y', 'z']

/** The speed's range, µm/s: the server takes more than none, to 100,000; the panel, from 1. */
export const SPEEDS: Range = { min: 1, max: 100_000 }

/** Axis `axis`'s travel, µm; none if the stage has no such axis. */
export function travel(caps: Capabilities, axis: Axis): Range | undefined {
  const found = caps.axes.find((a) => a.axis === axis)
  return found === undefined ? undefined : { min: found.travel.min, max: found.travel.max }
}

/** The most places a coordinate is shown to. */
export const MOST_PLACES = 3

/** The places a coordinate is shown to: enough for the stage's `resolution`, µm, and no more
 * than `MOST_PLACES`. */
export function places(resolution: number): number {
  if (!(resolution > 0)) return MOST_PLACES
  return Math.min(MOST_PLACES, Math.max(0, Math.ceil(-Math.log10(resolution))))
}

/** The pad's steps, µm: along x and y, and along z; each with the one chosen first. */
export const STEPS = {
  xy: { choices: [1, 10, 100, 1_000], first: 100 },
  z: { choices: [0.5, 5, 50], first: 5 },
} as const

/** Which of the pad's steps `axis` takes. */
export const stepsOf = (axis: Axis): keyof typeof STEPS => (axis === 'z' ? 'z' : 'xy')

/** A jog's speed along `axis`, µm/s: the stage's speed, held to the axis's fastest. */
export function jogSpeed(caps: Capabilities, axis: Axis, speed: number): number {
  const fastest = caps.axes.find((a) => a.axis === axis)?.max_speed
  return fastest === undefined ? speed : Math.min(speed, fastest)
}

/** A way along x or y as the image shows it: the stage's move of 1 µm that way, and the stage's
 * axis nearest it, along which it jogs, as a jog is along one axis. */
export interface ImageWay {
  move: { x: number; y: number }
  jog: Way
}

/**
 * `way`, along x or y, taken as the image's through `matrix`, the calibration's
 * `camera_to_stage`: +x the image's right, its columns', and +y its up, its rows' other way. The
 * stage goes towards what lies that way in the image, so the view does too. Of the two, the one
 * nearer the stage's x jogs x and the other y, so a camera turned by 45° still has both.
 */
export function imageWay(way: Way, matrix: Matrix): ImageWay {
  const [[a = 0, b = 0] = [], [c = 0, d = 0] = []] = matrix
  const along = way.axis === 'x' ? { x: a, y: c } : { x: -b, y: -d }
  const per = way.sign / Math.hypot(along.x, along.y)
  const move = { x: along.x * per, y: along.y * per }
  const upright = Math.abs(a) >= Math.abs(c)
  const axis = (way.axis === 'x') === upright ? 'x' : 'y'
  return { move, jog: { axis, sign: move[axis] < 0 ? -1 : 1 } }
}
