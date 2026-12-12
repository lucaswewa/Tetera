/**
 * The stage as its panel shows it (P4.06b): its axes, each axis's travel, a coordinate's places
 * by the stage's resolution, and the range of the speed of moves that name none.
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
