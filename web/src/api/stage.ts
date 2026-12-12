/**
 * The stage as more than one feature reads it (P4.06b, moved here by P4.07a, for the stage's
 * panel and the scan's form): its axes and each one's travel, and a place as shown, to its
 * resolution.
 */
import type { components } from './schema'

export type Capabilities = components['schemas']['stage_capabilities_value']
export type Position = components['schemas']['stage_position_value']
export type Axis = 'x' | 'y' | 'z'

/** A range, µm or µm/s. */
export interface Range {
  min: number
  max: number
}

/** The stage's axes, in the order shown. */
export const AXES: readonly Axis[] = ['x', 'y', 'z']

/** How often the capabilities are read, ms: they don't change while the server runs. */
export const CAPABILITIES_EVERY = 600_000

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

/** `at` to the places shown, for a field to start from. */
export function rounded(at: Position, caps: Capabilities): Position {
  const shown = places(caps.resolution)
  const round = (value: number) => Number(value.toFixed(shown))
  return { x: round(at.x), y: round(at.y), z: round(at.z) }
}
