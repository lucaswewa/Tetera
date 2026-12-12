// The instrument's jobs (P4.04b′), as the `jobs` Thing has them: their shape, read from what the
// server says and nothing of another shape taken, and their sums.
import type { components } from '../../api/schema'
import type { Level } from '../../ui/notices'

/** A job, as the server says it. */
export type Job = components['schemas']['jobs_active_value'][number]

/** Where a job stands. */
export type State = Job['state']

/** How a job may end. */
export type End = Extract<State, 'succeeded' | 'failed' | 'cancelled'>

/** A job that has ended. */
export type Ended = Job & { state: End }

/** How many ended jobs the panel shows. */
export const SHOWN_ENDED = 10

/** How many jobs `jobs.list` is asked for: the newest, ended or not. */
export const LISTED = 50

const STATES: readonly string[] = ['queued', 'running', 'succeeded', 'failed', 'cancelled']
const ENDS: readonly string[] = ['succeeded', 'failed', 'cancelled']

/** Each end's notice. */
export const NOTICES: Readonly<Record<End, Level>> = {
  succeeded: 'success',
  failed: 'failure',
  cancelled: 'info',
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** Whether `value` is a job, by the fields the app reads. */
export function isJob(value: unknown): value is Job {
  return (
    isRecord(value) &&
    typeof value.id === 'string' &&
    typeof value.name === 'string' &&
    typeof value.state === 'string' &&
    STATES.includes(value.state) &&
    typeof value.progress === 'number' &&
    Array.isArray(value.log)
  )
}

/** Whether `job` has ended. */
export const hasEnded = (job: Job): job is Ended => ENDS.includes(job.state)

/** `value` read as a list of jobs: undefined for one not of that shape. */
export function readJobs(value: unknown): Job[] | undefined {
  return Array.isArray(value) && value.every(isJob) ? value : undefined
}

/** The newest ended jobs of `listed`, newest first as `jobs.list` gives them, at most ten. */
export function lastEnded(listed: readonly Job[]): Ended[] {
  return listed.filter(hasEnded).slice(0, SHOWN_ENDED)
}

/** `progress`, 0 to 1, as a whole share of a hundred. */
export function percent(progress: number): number {
  return Math.round(Math.min(Math.max(progress, 0), 1) * 100)
}

/** The hardware job running, if one is: it holds the instrument, whose controls wait for it, as
 * the server refuses them meanwhile (P4.06c). A queued one holds nothing yet. */
export function hardwareJob(active: readonly Job[] | undefined): Job | undefined {
  return active?.find((j) => j.kind === 'hardware' && j.state === 'running')
}
