// Calibration's wizard (P4.11b): its steps as the server says them, each one's last job, the
// wizard's place, and what each step found, from the current set; and an objective's versions.
// Pure, so they are tested without a page. The place is the server's (OScope's W8.3): the step
// whose job is queued or running, or else the first the current set lacks, so a reload, or
// another page, finds the wizard where it was.
import type { components } from '../../api/schema'

/** A step, as `calibration.steps` says it. */
export type Step = components['schemas']['calibration_steps_value'][number]

/** A calibration's version, as `calibration.sets` lists them. */
export type CalibrationSet = components['schemas']['calibration_sets_value'][number]

/** A job, as `jobs.active` and `jobs.list` give them. */
export type Job = components['schemas']['jobs_active_value'][number]

/** The calibration target on the simulator's stage. */
export type Target = NonNullable<components['schemas']['simulation_target_value']>

/** The parts a set holds, in the steps' order. */
export const PARTS = ['dark', 'flat', 'pixel_size', 'colour'] as const

/** A part, and the step that measures it. */
export type Part = (typeof PARTS)[number]

/** The actions that measure each part. */
export const ACTIONS = {
  dark: '/calibration/dark',
  flat: '/calibration/flat',
  pixel_size: '/calibration/pixel_size',
  colour: '/calibration/colour',
} as const

/** How a step stands: its last job's state while it is queued or running, or if it failed or
 * was cancelled; or else whether the current set has its part. */
export type StepState = 'todo' | 'done' | 'queued' | 'running' | 'failed' | 'cancelled'

/** Whether `part` is one of the steps'. */
export const isPart = (part: string): part is Part => (PARTS as readonly string[]).includes(part)

/** The part `job` measures, if it is a calibration's: the server names them `calibration
 * <part>`. */
export function partOf(job: Pick<Job, 'name'>): Part | undefined {
  const [first, part] = job.name.split(' ')
  return first === 'calibration' && part !== undefined && isPart(part) ? part : undefined
}

/** Each part's newest job among `jobs`, by its id, which sorts by when it was made; of two with
 * the same id, the later in `jobs`, so the active jobs, given last, are newer than those listed. */
export function lastJobs(jobs: readonly Job[]): Partial<Record<Part, Job>> {
  const last: Partial<Record<Part, Job>> = {}
  for (const job of jobs) {
    const part = partOf(job)
    if (part === undefined) continue
    const before = last[part]
    if (before === undefined || job.id >= before.id) last[part] = job
  }
  return last
}

/** Whether `job` is yet to end. */
export const going = (job: Job | undefined): boolean =>
  job?.state === 'queued' || job?.state === 'running'

/** How `step` stands, with `job`, its last. */
export function stateOf(step: Step, job: Job | undefined): StepState {
  if (job !== undefined && job.state !== 'succeeded') return job.state
  return step.done ? 'done' : 'todo'
}

/** The wizard's place: the step whose job is queued or running; or else the first step not
 * done; or none, every step done. */
export function placeOf(
  steps: readonly Step[],
  last: Partial<Record<Part, Job>>,
): Part | undefined {
  const parts = steps.map((step) => step.part).filter(isPart)
  return (
    parts.find((part) => going(last[part])) ??
    steps.filter((step) => isPart(step.part) && !step.done).map((step) => step.part as Part)[0]
  )
}

/** What a set holds for a part, for its words: the version that measured it, and when. */
interface Measured {
  version: number
  at: string
}

/** The checkerboard a pixel was found on (P5.04b): a square's side, µm, and the pixel's
 * nominal size, µm, and the found's ratio to it, as its routine said them, if it did. */
export interface Checkerboard {
  pitch: number
  nominal?: number
  ratio?: number
}

/** What `set` holds for `part`, undefined if nothing: the darks, how many; the pixel, µm, and
 * the camera's angle, degrees, or the checkerboard it was found on; the white balance's gains and
 * the colours' error. */
export type Found =
  | (Measured & { part: 'dark'; darks: number })
  | (Measured & { part: 'flat' })
  | (Measured & { part: 'pixel_size'; pixel: number; angle: number; checkerboard?: Checkerboard })
  | (Measured & { part: 'colour'; gains: readonly number[]; error: number })

/** What `set` holds for `part`; the darks' newest measurement. */
export function foundOf(set: CalibrationSet | null | undefined, part: Part): Found | undefined {
  if (set === null || set === undefined) return undefined
  const when = ({ measured }: { measured: { version: number; at: string } }) => ({
    version: measured.version,
    at: measured.at,
  })
  if (part === 'dark') {
    const newest = [...set.darks].sort((a, b) => b.measured.version - a.measured.version)[0]
    return newest && { part, darks: set.darks.length, ...when(newest) }
  }
  if (part === 'flat') return set.flat ? { part, ...when(set.flat) } : undefined
  if (part === 'pixel_size') {
    const geometry = set.geometry
    if (!geometry) return undefined
    const found = { part, pixel: geometry.pixel_um, angle: geometry.angle_deg, ...when(geometry) }
    const board = geometry.checkerboard
    if (!board) return found
    const report = geometry.measured.report as Record<string, unknown> | null
    const number = (key: string) =>
      typeof report?.[key] === 'number' ? (report[key] as number) : undefined
    const checkerboard: Checkerboard = { pitch: board.pitch_um }
    const nominal = number('nominal_pixel_um')
    const ratio = number('ratio')
    if (nominal !== undefined) checkerboard.nominal = nominal
    if (ratio !== undefined) checkerboard.ratio = ratio
    return { ...found, checkerboard }
  }
  const colour = set.colour
  return colour
    ? { part, gains: colour.white_balance, error: colour.error, ...when(colour) }
    : undefined
}

/** The parts `set` holds, in the steps' order. */
export const partsOf = (set: CalibrationSet): Part[] =>
  PARTS.filter((part) => foundOf(set, part) !== undefined)

/** `objective`'s versions among `sets`, the newest first. */
export const versionsOf = (sets: readonly CalibrationSet[], objective: string): CalibrationSet[] =>
  sets.filter((set) => set.objective === objective).sort((a, b) => b.version - a.version)

/** What an error says. */
export const said = (error: unknown) => (error instanceof Error ? error.message : String(error))
