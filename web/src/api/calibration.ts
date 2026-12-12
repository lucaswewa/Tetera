/**
 * The calibration for the objective fitted, as the live view's µm and the stage's arrows use it
 * (P4.06c′, P4.06c″): where the camera lies against the stage, and the objective it was measured
 * through. `calibration.current` is read, not observed, so it is read again as the objective
 * changes and as a hardware job, a calibration among them, ends.
 */
import { computed, watch, type ComputedRef } from 'vue'
import { useProperty, useThings } from './live'
import type { components } from './schema'

export type Objective = NonNullable<components['schemas']['objective_current_value']>
type CalibrationSet = NonNullable<components['schemas']['calibration_current_value']>
export type Geometry = NonNullable<CalibrationSet['geometry']>
/** A 2 × 2 matrix, row by row: a geometry's `camera_to_stage`, µm a sensor pixel, unbinned. */
export type Matrix = readonly (readonly number[])[]
type Active = readonly { id: string; kind: string }[]

/** How often the calibration is read with nothing to say it changed, ms. */
const EVERY = 60_000

/** The objective fitted, null for none and undefined until it is known; and its calibration's
 * geometry, undefined without one; and whether it is known to have none, so a pixel's size is
 * nominal (P4.07a″): not before both are read. While the calling component lasts. */
export function useCalibration(): {
  objective: ComputedRef<Objective | null | undefined>
  geometry: ComputedRef<Geometry | undefined>
  nominal: ComputedRef<boolean>
} {
  const things = useThings()
  const fitted = useProperty('objective', 'current')
  const current = useProperty('calibration', 'current', EVERY)
  const active = useProperty('jobs', 'active')
  const objective = computed(() => fitted.state.value?.value as Objective | null | undefined)
  const geometry = computed(() => {
    const set = current.state.value?.value as CalibrationSet | null | undefined
    const now = objective.value
    if (set === null || set === undefined || now === null || now === undefined) return undefined
    // Another objective's, until it is read again.
    if (set.objective !== now.name) return undefined
    return set.geometry ?? undefined
  })
  const nominal = computed(() => {
    const set = current.state.value?.value as CalibrationSet | null | undefined
    const now = objective.value
    if (set === undefined || now === null || now === undefined) return false
    return set === null || (set.objective === now.name && !set.geometry)
  })
  const again = async () => {
    await things.load()
    await things.thing('calibration')?.read('current')
  }
  watch(
    () => (objective.value === undefined ? undefined : (objective.value?.name ?? null)),
    (now, before) => {
      if (before !== undefined && now !== before) void again()
    },
  )
  watch(
    () =>
      ((active.state.value?.value as Active | undefined) ?? [])
        .filter((job) => job.kind === 'hardware')
        .map((job) => job.id),
    (now, before) => {
      if (before.some((id) => !now.includes(id))) void again()
    },
  )
  return { objective, geometry, nominal }
}
