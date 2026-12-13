// The runs made from the Workspace while the app is open (P4.09b): a saved recipe on a dataset, a
// job each (`pipeline.run`), the newest first. Each is followed as the Scan tab's workflows are:
// the page tells the store the active jobs, a run's job is taken from them as it goes on, and its
// end is read once it has left them. Its end says what it gave: its results, and whether they were
// there already, from a run of the same recipe on the same inputs.
import { defineStore } from 'pinia'
import { shallowReactive, shallowRef } from 'vue'
import { act, type Output } from '../../api/actions'
import { useApi } from '../../api/client'
import { ApiError } from '../../api/errors'

export type Job = Output<'/jobs/get'>
/** One of a dataset's results, with its provenance. */
export type Result = Output<'/pipeline/results'>[number]
export type Provenance = Result['provenance']

/** What a run's job gives once it has succeeded (`tetera-workflows`' `BatchResult`). */
export interface Batch {
  /** Its results, by output. */
  results: { output: string; dataset: Result['dataset'] }[]
  /** Whether they were there already. */
  reused: boolean
  /** Their provenance: when reused, that of the run that made them. */
  provenance: Provenance
  /** The frames it ran on. */
  frames: number
  /** The time it took, s. */
  seconds: number
}

/** A dataset, as a run names it. */
export interface Named {
  id: string
  name: string
}

/** How a run runs. */
export interface Options {
  /** In whole frames, or else in tiles: of `tile`, or the server's own size. */
  whole: boolean
  tile?: readonly number[] | undefined
  /** Where the colour nodes' white balance and matrix come from. */
  colour: 'calibration' | 'recipe'
}

/** A run: its recipe, its dataset and its job, as last told. */
export interface Run {
  recipe: string
  dataset: Named
  job: Job
}

export const isOn = (job: Job): boolean => job.state === 'queued' || job.state === 'running'

/** What `job` gave, once it has succeeded. */
export const batchOf = (job: Job): Batch | undefined =>
  job.state === 'succeeded' ? (job.result as Batch) : undefined

/** How a run of `provenance` ran: in its tiles, or whole frames when it ran without. The colour
 * isn't said, so it is the calibration's. */
export const optionsOf = ({ tiles }: Provenance): Options =>
  tiles
    ? { whole: false, tile: tiles, colour: 'calibration' }
    : { whole: true, colour: 'calibration' }

export const useRuns = defineStore('recipe-runs', () => {
  const api = useApi()
  /** The newest first. */
  const all = shallowRef<readonly Run[]>([])

  /** Runs `recipe` on each of `datasets` in turn, as `options` say. What the server refuses is
   * given back, by the dataset's id; each started is a run. */
  async function start(
    recipe: string,
    datasets: readonly Named[],
    options: Options,
  ): Promise<Map<string, string>> {
    const refused = new Map<string, string>()
    for (const dataset of datasets) {
      try {
        const job = await act(api, '/pipeline/run', {
          dataset: dataset.id,
          recipe,
          colour: options.colour,
          ...(options.whole ? { whole: true } : options.tile ? { tile: [...options.tile] } : {}),
        })
        const run = shallowReactive<Run>({ recipe, dataset, job })
        all.value = [run, ...all.value]
        // Over already, it may never be told among the active jobs.
        void settle(run)
      } catch (e) {
        refused.set(dataset.id, e instanceof Error ? e.message : String(e))
      }
    }
    return refused
  }

  /** Takes the `active` jobs: each run's as it goes on, and its end once it is no longer among
   * them. */
  function follow(active: readonly Job[]): void {
    for (const run of all.value) {
      if (!isOn(run.job)) continue
      const now = active.find(({ id }) => id === run.job.id)
      if (now !== undefined) run.job = now
      else void settle(run)
    }
  }

  /** Reads how `run`'s job stands. Not read, it is read again as the active jobs are next told;
   * one the server no longer knows of is let go. */
  async function settle(run: Run): Promise<void> {
    const id = run.job.id
    const job = await act(api, '/jobs/get', { id }).catch((e: unknown) =>
      e instanceof ApiError && e.reason === 'not_found' ? null : undefined,
    )
    if (job === null) all.value = all.value.filter((one) => one !== run)
    else if (job !== undefined) run.job = job
  }

  return { all, start, follow }
})

/** A run's results, as a dataset's results give them: those of one key. */
export interface Ran {
  key: string
  provenance: Provenance
  /** When its first result was made. */
  created: string
  outputs: { output: string; dataset: Result['dataset'] }[]
}

/** `results`, the newest first, by the run that made them: the newest run first, each run's
 * outputs in the order given. */
export function byRun(results: readonly Result[]): Ran[] {
  const runs = new Map<string, Ran>()
  for (const { output, dataset, provenance } of results) {
    const { key } = provenance
    const ran = runs.get(key) ?? { key, provenance, created: dataset.created, outputs: [] }
    ran.outputs.push({ output, dataset })
    if (dataset.created < ran.created) ran.created = dataset.created
    runs.set(key, ran)
  }
  return [...runs.values()]
}

/** What a run ran on, as its provenance names it (`tetera-workflows`' batch). */
export interface RanOn {
  dataset?: string
  calibration?: { objective?: string; version?: number } | null
  /** Each of the recipe's inputs, and what it was given: `frames`, `calibration.dark` or
   * `calibration.flat`. */
  given?: Record<string, string>
}
