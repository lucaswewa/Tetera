/**
 * A scan being run (P4.07b): how it stands, from what the server tells of it, its `running` and
 * its job. Pure, so a test drives it with what a server told.
 */
import type { Output } from '../../api/actions'
import type { components } from '../../api/schema'
import type { Plan } from './form'

/** The running scan, as the server tells each step. */
export type Running = NonNullable<components['schemas']['scan_running_value']>
export type Job = Output<'/jobs/get'>
type Result = NonNullable<components['schemas']['scan_last_value']>

/** How a run stands: waiting for the hardware job before it, taking its tiles, asked to pause
 * at the next, held there, or over. */
export type RunState =
  'queued' | 'running' | 'pausing' | 'paused' | 'succeeded' | 'failed' | 'cancelled'

export interface Run {
  /** Its job's id. */
  readonly job: string
  readonly state: RunState
  /** Its plan: the one it was started with, until the server gives the scan's own. */
  readonly plan: Plan | undefined
  /** How many of its tiles are taken: those before the one it is at. */
  readonly taken: number
  /** Why it failed. */
  readonly error?: string | undefined
  /** Whether nothing of it is kept: the service stopped in the middle of it, and the store clears
   * what was being written when it next starts. */
  readonly lost?: boolean
  /** What it made, and how long it took, s, once it has succeeded. */
  readonly made?: { readonly dataset: Result['dataset']; readonly seconds: number }
}

const OVER: readonly RunState[] = ['succeeded', 'failed', 'cancelled']
export const isOver = (run: Run): boolean => OVER.includes(run.state)

/** The run of job `job`, not yet heard of again. */
export const begun = (job: string, plan?: Plan): Run => ({ job, state: 'queued', plan, taken: 0 })

/** `run` as the server tells it now. */
export function told(run: Run, now: Running): Run {
  const held = now.message === 'paused' ? 'paused' : 'pausing'
  // Between the last tile and the end, no tile is at hand, and all are taken.
  const taken = now.tile ? now.tile.index : now.done >= 1 ? total(run) : run.taken
  return { ...run, state: now.paused ? held : 'running', taken }
}

/** `run` as its job ended; as it was, if it hasn't. The tiles taken before it stopped are kept. */
export function ended(run: Run, job: Job): Run {
  if (job.state === 'queued' || job.state === 'running') return run
  if (job.state !== 'succeeded') {
    const error = job.error ?? undefined
    return { ...run, state: job.state, error, lost: error?.startsWith('interrupted: ') === true }
  }
  const { dataset, plan, tiles, seconds } = job.result as Result
  return { ...run, state: 'succeeded', plan, taken: tiles.length, made: { dataset, seconds } }
}

/** How many tiles `run` has to take. */
export const total = (run: Run): number => run.plan?.positions.length ?? 0

/** How long the rest should take, s: its tiles' share of the plan's estimate. */
export function left(run: Run): number {
  return run.plan === undefined ? 0 : run.plan.estimate_s * (1 - run.taken / total(run))
}

/** What a drawing shows of a run: how many tiles are taken, and how the one after them is marked:
 * next, at fault, or not at all. */
export interface Filled {
  readonly taken: number
  readonly mark: 'next' | 'fault' | undefined
}

export function filled(run: Run): Filled {
  const mark = run.state === 'failed' ? 'fault' : isOver(run) ? undefined : 'next'
  return { taken: run.taken, mark: run.taken < total(run) ? mark : undefined }
}
