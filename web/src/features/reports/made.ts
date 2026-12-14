// The reports made while the app is open (P4.10d⁗): a template made of a dataset, a job each
// (`reports.make`), the newest first, followed as the recipes' runs are (P4.09b): the page tells
// the store the active jobs, a report's job is taken from them as it goes on, and its end is read
// once it has left them. Its end names the report, an artifact of the dataset's. One may be
// cancelled while it is queued or running.
import { defineStore } from 'pinia'
import { shallowReactive, shallowRef } from 'vue'
import { act, type Output } from '../../api/actions'
import { useApi } from '../../api/client'
import { ApiError } from '../../api/errors'

export type Job = Output<'/jobs/get'>

/** A dataset, as a report names it. */
export interface Named {
  id: string
  name: string
}

/** A report being made, or made: its template, its dataset and its job, as last told. */
export interface Made {
  template: string
  dataset: Named
  job: Job
}

export const isOn = (job: Job): boolean => job.state === 'queued' || job.state === 'running'

/** The report's artifact, once its job has succeeded. */
export const reportOf = (job: Job): string | undefined =>
  job.state === 'succeeded' ? (job.result as { artifact: string }).artifact : undefined

export const useMade = defineStore('reports-made', () => {
  const api = useApi()
  /** The newest first. */
  const all = shallowRef<readonly Made[]>([])

  /** `template` made of `dataset`: a job, unless the server refuses, saying why. */
  async function start(template: string, dataset: Named): Promise<void> {
    const job = await act(api, '/reports/make', { template, dataset: dataset.id })
    const made = shallowReactive<Made>({ template, dataset, job })
    all.value = [made, ...all.value]
    // Over already, it may never be told among the active jobs.
    void settle(made)
  }

  /** Takes the `active` jobs: each report's as it goes on, and its end once it is no longer
   * among them. */
  function follow(active: readonly Job[]): void {
    for (const made of all.value) {
      if (!isOn(made.job)) continue
      const now = active.find(({ id }) => id === made.job.id)
      if (now !== undefined) made.job = now
      else void settle(made)
    }
  }

  /** Reads how `made`'s job stands. Not read, it is read again as the active jobs are next told;
   * one the server no longer knows of is let go. */
  async function settle(made: Made): Promise<void> {
    const job = await act(api, '/jobs/get', { id: made.job.id }).catch((e: unknown) =>
      e instanceof ApiError && e.reason === 'not_found' ? null : undefined,
    )
    if (job === null) all.value = all.value.filter((one) => one !== made)
    else if (job !== undefined) made.job = job
  }

  /** `made`'s job asked to stop, as the server then tells it: running, it stops at its next
   * block, and is told among the active jobs until it has. Refused, it says why. */
  async function cancel(made: Made): Promise<void> {
    if (!isOn(made.job) || made.job.cancel_requested) return
    made.job = await act(api, '/jobs/cancel', { id: made.job.id })
  }

  return { all, start, follow, cancel }
})
