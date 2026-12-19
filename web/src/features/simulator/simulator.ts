// The simulator as its section shows it (P4.11b′): the sample on the stage and a target in its
// place, the faults it shows on demand, the ranges of the sample's fields, and what the stage and
// the camera say in the status. Pure, so they are tested without a page.

/** The sample on the stage, as the simulation Thing has it: its seed, its section's thickness,
 * µm, and whether it lies folded; its surface and its pieces aren't the section's to set. */
export interface Sample {
  seed: number
  thickness: number
  folds: boolean
}

/** The targets, in the section's order: a stage micrometer, the 24-patch colour chart, and a
 * checkerboard (P5.04b). */
export const TARGETS = ['micrometer', 'colour_chart', 'checkerboard'] as const

/** A target. */
export type TargetKind = (typeof TARGETS)[number]

/** A target on the stage: which, and its centre on the slide, µm. */
export interface Target {
  kind: TargetKind
  centre: [number, number]
}

/** The faults, in the section's order: the stage's, then the camera's. */
export const FAULTS = ['stage_stall', 'stage_alarm', 'stage_limit', 'camera_stall'] as const

/** A fault the simulator shows when asked. */
export type Fault = (typeof FAULTS)[number]

/** The parts of the status the faults show in, in the section's order. */
export const PARTS = ['stage', 'camera'] as const

/** A part of the status. */
export type Part = (typeof PARTS)[number]

/** The levels the server says, which have words. */
export const LEVELS = ['ok', 'degraded', 'fault'] as const

/** Whether `level` is one with words. */
export const known = (level: string): level is (typeof LEVELS)[number] =>
  (LEVELS as readonly string[]).includes(level)

/** A seed's least; a section's thickness, µm, as the server takes it. */
export const SEEDS = { min: 0 } as const
export const THICKNESS = { min: 3, max: 5 } as const

/** The sample a form starts from when none is on the stage: the server's own thickness. */
export const FIRST: Sample = { seed: 1, thickness: 4, folds: false }

/** What `load` is sent for `sample`: its three parts, a section over the whole slide, in no
 * pieces, and the simulator's own surface. */
export const loadInput = ({ seed, thickness, folds }: Sample) => ({
  seed,
  thickness,
  folds,
  pieces: [],
})

/** What `load_target` is sent for `kind` at (`x`, `y`), µm: no place, NaN for none, puts it
 * under the objective. Both or neither: one alone is none. */
export function targetInput(
  kind: TargetKind,
  x: number,
  y: number,
): { kind: TargetKind; x?: number; y?: number } {
  return Number.isNaN(x) || Number.isNaN(y) ? { kind } : { kind, x, y }
}

/** A part of the status as the server says it: its level, and why. */
export interface Told {
  level: string
  reasons: string[]
}

/** What `status` says of `part`, if it says anything. */
export function told(status: unknown, part: Part): Told | undefined {
  const subsystems = (status as { subsystems?: unknown } | null | undefined)?.subsystems
  if (!Array.isArray(subsystems)) return undefined
  const found = (subsystems as { name?: unknown; level?: unknown; reasons?: unknown }[]).find(
    (one) => one.name === part,
  )
  if (found === undefined || typeof found.level !== 'string') return undefined
  const reasons = Array.isArray(found.reasons)
    ? found.reasons.filter((one): one is string => typeof one === 'string')
    : []
  return { level: found.level, reasons }
}
