/**
 * What may spoil a scan, said before it is run (P4.07a″), and how many bytes it holds. Pure, so
 * a test reads it.
 */
import type { components } from '../../api/schema'
import type { Plan } from './form'

type Camera = components['schemas']['camera_capabilities_value']
export type Disk = components['schemas']['system_disks_value'][number]

/** The bytes of a sample: a scan is taken at 12 bits, each in two bytes. */
const SAMPLE = 2

/** What `plan`'s tiles hold before compression: each the whole sensor's pixels, the camera's
 * first mode's, whatever the live view reads out; twice that straightened, the raw beside them
 * (P5.06d). */
export function size(plan: Plan, camera: Camera, straighten: boolean): number | undefined {
  const whole = camera.modes[0]
  const datasets = straighten ? 2 : 1
  return whole && datasets * plan.positions.length * whole.width * whole.height * SAMPLE
}

/** The bytes free where the datasets go: the data root's disk, not the scratch folder's. */
export const free = (disks: readonly Disk[]) => disks.find((d) => d.role === 'data')?.free

/** A warning: what it is about, and what it says. */
export type Warning =
  | { readonly about: 'objective' }
  | { readonly about: 'nominal'; readonly objective: string }
  | { readonly about: 'disk'; readonly needs: number; readonly free: number }

/** What the warnings are made from, each undefined until it is known. */
export interface Known {
  /** The objective fitted, by name; null for none. */
  readonly objective: string | null | undefined
  /** Whether its pixel size is known not to be calibrated. */
  readonly nominal: boolean
  /** Whether the scan is an area, whose tiles overlap. */
  readonly area: boolean
  readonly needs: number | undefined
  readonly free: number | undefined
}

/** The warnings, the one that stops the scan first. */
export function warnings({ objective, nominal, area, needs, free }: Known): Warning[] {
  const all: Warning[] = []
  if (objective === null) all.push({ about: 'objective' })
  if (nominal && area && typeof objective === 'string') all.push({ about: 'nominal', objective })
  if (needs !== undefined && free !== undefined && needs > free)
    all.push({ about: 'disk', needs, free })
  return all
}
