/**
 * The stage as its panel shows it (P4.06b): its axes, each axis's travel, a coordinate's places
 * by the stage's resolution, and the range of the speed of moves that name none; and the pad's
 * steps, and a jog's speed (P4.06b′).
 */
import type { components } from '../../api/schema'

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
