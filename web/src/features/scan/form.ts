/**
 * The scan's form (P4.07a): what it holds, where it starts, and the request it makes of
 * `scan.preview`. Pure, so a test reads it without a page. Each pattern keeps its own fields, so
 * going from one to another and back loses nothing typed.
 */
import type { Input, Output } from '../../api/actions'
import { rounded, travel, type Capabilities, type Position } from '../../api/stage'

/** What the plan is asked with. */
export type PlanRequest = Input<'/scan/preview'>
/** The server's plan. */
export type Plan = Output<'/scan/preview'>

/** The patterns, by the server's names, in the order shown. */
export const KINDS = ['snake', 'z_range', 'z_around'] as const
export type Kind = (typeof KINDS)[number]

/** When an area autofocuses, in the order shown. */
export const AUTOFOCUS = ['never', 'first', 'every'] as const
export type Autofocus = (typeof AUTOFOCUS)[number]

/** The least z step, µm: under any objective's depth of field. */
export const LEAST_STEP = 0.1
/** The most positions a plan holds, as the server's (`MOST_POSITIONS`). */
export const MOST_POSITIONS = 100_000
/** The longest settle, ms. */
export const LONGEST_SETTLE = 60_000
/** How far a z range starts either side of where the stage is, µm. */
const REACH = 10

/** The form, as typed: places in µm, NaN until the stage's place is known. */
export interface ScanForm {
  kind: Kind
  /** An area's opposite corners. */
  area: { x0: number; y0: number; x1: number; y1: number }
  /** What neighbouring tiles share, %. */
  overlap: number
  autofocus: Autofocus
  /** How many tiles apart, when it is every so many. */
  every: number
  range: { from: number; to: number; step: number }
  around: { planes: number; step: number }
  settle: number
  /** Whose exposure: the live view's, or the scan's own, ms. */
  exposure: 'live' | 'own'
  exposureMs: number
  /** Whether its tiles are straightened against the vibration, the raw beside them (P5.06d). */
  straighten: boolean
  /** The project its dataset goes in, by name; empty until one is chosen. */
  project: string
  /** The dataset's name; empty for the date and time it starts. */
  name: string
}

/** A form not yet placed. */
export const fresh = (): ScanForm => ({
  kind: 'snake',
  area: { x0: NaN, y0: NaN, x1: NaN, y1: NaN },
  overlap: 10,
  autofocus: 'never',
  every: 10,
  range: { from: NaN, to: NaN, step: 1 },
  around: { planes: 11, step: 1 },
  settle: 50,
  exposure: 'live',
  exposureMs: 10,
  straighten: false,
  project: '',
  name: '',
})

/** Whether the form has its places. */
export const isPlaced = (form: ScanForm): boolean => !Number.isNaN(form.area.x0)

/** Starts the form from `at`, where the stage is: both corners there, a scan of one tile, and the
 * z range about it, held to its travel. One placed already is let be. */
export function place(form: ScanForm, at: Position, caps: Capabilities): void {
  if (isPlaced(form)) return
  const { x, y, z } = rounded(at, caps)
  const { min, max } = travel(caps, 'z') ?? { min: -Infinity, max: Infinity }
  form.area = { x0: x, y0: y, x1: x, y1: y }
  form.range.from = Math.max(min, z - REACH)
  form.range.to = Math.min(max, z + REACH)
}

/** What the plan is asked with: the chosen pattern's fields only, and an autofocus for an area
 * only, as the server takes it. */
export function request(form: ScanForm): PlanRequest {
  const every = {
    settle_ms: form.settle,
    ...(form.exposure === 'own' ? { exposure_ms: form.exposureMs } : {}),
    ...(form.straighten ? { straighten: true } : {}),
  }
  if (form.kind === 'z_range') return { pattern: { kind: 'z_range', ...form.range }, ...every }
  if (form.kind === 'z_around') return { pattern: { kind: 'z_around', ...form.around }, ...every }
  return {
    pattern: { kind: 'snake', ...form.area, overlap: form.overlap / 100 },
    autofocus:
      form.autofocus === 'every' ? { at: 'every', tiles: form.every } : { at: form.autofocus },
    ...every,
  }
}
