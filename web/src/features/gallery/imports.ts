// Files brought into a project (P4.08c′, ADR-0043): each uploaded, its bytes told as they go, then
// imported by the server as a job, which is followed as the workflows follow theirs: the page
// tells the active jobs, whose list a job leaves as it ends, which is when its end is read. What
// went wrong is said at its file. Kept while the app is open, so that an upload goes on while the
// Gallery is left.
import { defineStore } from 'pinia'
import { shallowReactive, shallowRef } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { ApiError } from '../../api/errors'
import type { components } from '../../api/schema'
import { upload } from '../../api/uploads'

export type Job = components['schemas']['jobs_active_value'][number]

/** Where a file stands. */
export type Stage = 'uploading' | 'importing' | 'imported' | 'failed' | 'cancelled'

/** A file brought into a project. */
export interface Import {
  /** Its own, among all brought while the app is open. */
  readonly key: number
  /** The project's name. */
  readonly project: string
  /** The file's name. */
  readonly name: string
  /** Its size, and how much of it has gone, bytes. */
  readonly bytes: number
  sent: number
  stage: Stage
  /** Its import's job, as last told. */
  job: Job | undefined
  /** The dataset it became. */
  dataset: string | undefined
  /** Why it failed, in the server's words; none when its job is no longer known. */
  error: string | undefined
  /** Whether it has been asked to stop. */
  cancelling: boolean
  /** Its upload's abort. */
  readonly stopping: AbortController
}

const ENDED: readonly Stage[] = ['imported', 'failed', 'cancelled']

/** Whether `one` has ended, however it ended. */
export const hasEnded = (one: Import): boolean => ENDED.includes(one.stage)

const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

export const useImports = defineStore('imports', () => {
  const api = useApi()
  /** All brought while the app is open, the newest last. */
  const all = shallowRef<readonly Import[]>([])
  let made = 0

  /** Brings `files` into project `project`, each uploaded and imported as it can be. */
  function bring(project: string, files: readonly File[]): void {
    const brought = files.map((file) => {
      made += 1
      const one = shallowReactive<Import>({
        key: made,
        project,
        name: file.name,
        bytes: file.size,
        sent: 0,
        stage: 'uploading',
        job: undefined,
        dataset: undefined,
        error: undefined,
        cancelling: false,
        stopping: new AbortController(),
      })
      void send(one, file)
      return one
    })
    all.value = [...all.value, ...brought]
  }

  async function send(one: Import, file: File): Promise<void> {
    try {
      const staged = await upload(api, file, {
        sent: (bytes) => (one.sent = bytes),
        signal: one.stopping.signal,
      })
      one.stage = 'importing'
      one.job = (await act(api, '/datasets/import', {
        project: one.project,
        upload: staged.id,
      })) as Job
      // Over already, it may never be told among the active jobs.
      await settle(one)
    } catch (e) {
      if (e instanceof ApiError && e.kind === 'aborted') one.stage = 'cancelled'
      else {
        one.stage = 'failed'
        one.error = why(e)
      }
    }
  }

  /** Takes `job`, `one`'s, as it now stands. */
  function take(one: Import, job: Job): void {
    one.job = job
    if (job.state === 'succeeded') {
      one.stage = 'imported'
      one.dataset = (job.result as { dataset?: string } | null)?.dataset
    } else if (job.state === 'failed') {
      one.stage = 'failed'
      one.error = job.error ?? ''
    } else if (job.state === 'cancelled') one.stage = 'cancelled'
  }

  /** Reads how `one`'s job stands. Not read, it is read again as the active jobs are next told. */
  async function settle(one: Import): Promise<void> {
    const id = one.job?.id
    if (id === undefined) return
    const job = await act(api, '/jobs/get', { id }).catch((e: unknown) =>
      e instanceof ApiError && e.reason === 'not_found' ? null : undefined,
    )
    // Read late, after its end was read, it is let be.
    if (job === undefined || one.stage !== 'importing') return
    // One the server no longer knows of failed, for all that can be told: said by the page.
    if (job === null) one.stage = 'failed'
    else take(one, job)
  }

  /** Takes the `active` jobs: each import's as it goes on, and its end once it is no longer
   * among them. */
  function follow(active: readonly Job[]): void {
    for (const one of all.value) {
      if (one.stage !== 'importing' || one.job === undefined) continue
      const id = one.job.id
      const now = active.find((job) => job.id === id)
      if (now === undefined) void settle(one)
      else take(one, now)
    }
  }

  /** Stops `one`: its upload given up, or its job cancelled; what the server refuses is thrown. */
  async function cancel(one: Import): Promise<void> {
    if (one.stage === 'uploading') one.stopping.abort()
    if (one.stage !== 'importing' || one.job === undefined || one.cancelling) return
    one.cancelling = true
    try {
      await act(api, '/jobs/cancel', { id: one.job.id })
    } catch (e) {
      one.cancelling = false
      throw e
    }
  }

  /** Puts away `one`, once it has ended. */
  function dismiss(one: Import): void {
    if (hasEnded(one)) all.value = all.value.filter(({ key }) => key !== one.key)
  }

  /** Those brought into project `project`, the newest last. */
  const of = (project: string) => all.value.filter((one) => one.project === project)

  return { all, bring, follow, cancel, dismiss, of }
})
