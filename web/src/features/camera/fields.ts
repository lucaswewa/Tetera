// The camera panel's fields from the camera's capabilities (P4.06a, ADR-0041): each choice the
// camera offers, as the panel's choosers list them, and the ranges its numbers take. Pure, so
// a test reads them without a page. The values are the server's own (`components` in the
// generated types); a chooser's value is a string, so a mode, a depth or a binning is written
// as one and read back.
import type { components } from '../../api/schema'

/** What the camera can do. */
export type Capabilities = components['schemas']['camera_capabilities_value']
/** How it is set. */
export type Config = components['schemas']['camera_config_value']
/** A binning, across and down. */
export type Binning = Config['binning']
/** What starts each frame. */
export type Trigger = Config['trigger']

/** A chooser's option, as `ui/Select` takes it, its label's parts for the strings to say. */
export interface Choice<P = Record<string, never>> {
  readonly value: string
  readonly parts: P
}

/** A mode's label's parts: its name, its size, and its fastest rate at the depth chosen. */
export interface ModeParts {
  readonly name: string
  readonly width: number
  readonly height: number
  readonly fps: number
}

/** A mode's fastest rate at `depth` bits: 8, or in 16-bit words above (the HAL's `fps`). */
export function fps(mode: Capabilities['modes'][number], depth: number): number {
  return depth > 8 ? mode.max_fps_16 : mode.max_fps
}

/** The modes, each with its size and its fastest rate at `depth` bits, in the camera's order. */
export function modes(capabilities: Capabilities, depth: number): Choice<ModeParts>[] {
  return capabilities.modes.map((mode) => ({
    value: String(mode.id),
    parts: { name: mode.name, width: mode.width, height: mode.height, fps: fps(mode, depth) },
  }))
}

/** The bit depths mode `mode` reads out at, deepest first; none for a mode it hasn't. */
export function depths(capabilities: Capabilities, mode: number): Choice<{ bits: number }>[] {
  const found = capabilities.modes.find((m) => m.id === mode)
  return [...(found?.bit_depths ?? [])]
    .sort((a, b) => b - a)
    .map((bits) => ({ value: String(bits), parts: { bits } }))
}

/** A binning as a chooser's value: `2x2`. */
export const binningValue = (b: Binning): string => `${b.x}x${b.y}`

/** A chooser's value as a binning; undefined for one that isn't. */
export function readBinning(value: string): Binning | undefined {
  const found = /^(\d+)x(\d+)$/.exec(value)
  if (found === null) return undefined
  const [x, y] = [Number(found[1]), Number(found[2])]
  return x >= 1 && y >= 1 ? { x, y } : undefined
}

/** The binnings it offers, none first, each once, in the camera's order after it. */
export function binnings(capabilities: Capabilities): Choice<Binning>[] {
  const all = [{ x: 1, y: 1 }, ...capabilities.binnings]
  const seen = new Set<string>()
  return all.flatMap((b) => {
    const value = binningValue(b)
    if (seen.has(value)) return []
    seen.add(value)
    return [{ value, parts: b }]
  })
}

/** The triggers it takes, free-running first. */
export function triggers(capabilities: Capabilities): Choice<{ trigger: Trigger }>[] {
  const all: Trigger[] = ['free_run', ...capabilities.triggers.filter((t) => t !== 'free_run')]
  return all.map((trigger) => ({ value: trigger, parts: { trigger } }))
}

/** A setting's range, as a number field takes it. */
export interface Range {
  readonly min: number
  readonly max: number
}

/**
 * `value` to four significant figures, as a range's end is shown: a camera's own limits carry its
 * float's noise, 0.07550000083938357 ms for the MIChrome 20's 0.0755 (P5.03c″).
 */
export const figures = (value: number): number => Number(value.toPrecision(4))

/** The exposures it takes, ms. */
export const exposures = (capabilities: Capabilities): Range => ({
  min: capabilities.exposure_ms.min,
  max: capabilities.exposure_ms.max,
})

/** The gains it takes. */
export const gains = (capabilities: Capabilities): Range => ({
  min: capabilities.gain.min,
  max: capabilities.gain.max,
})

/**
 * A step for a number field showing `value`: a tenth of its order, at least 0.01, so the arrows
 * move an exposure of 10 ms by 1 and one of 0.1 ms by 0.01; 1 for a value that isn't above 0.
 */
export function stepFor(value: number): number {
  if (!(value > 0)) return 1
  const order = Math.floor(Math.log10(value))
  return Math.max(0.01, 10 ** (order - 1))
}
