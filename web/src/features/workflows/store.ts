// What is chosen in the Scan tab, Tetera's own scan or something an extension offers, and for each
// offer what is typed in its form, and its run (P4.07c′): kept while the app is open, as the tab is
// taken down when it is left. A run is followed as the Scan tab's is: the tab tells it the active
// jobs, whose list a job leaves as it ends, which is when its end is read.
import { defineStore } from 'pinia'
import { ref, shallowReactive } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { ApiError } from '../../api/errors'
import type { components } from '../../api/schema'
import { given, initial, type Value } from '../../ui/schema/schema'
import type { Offer, Press } from './offers'

export type Job = components['schemas']['jobs_active_value'][number]

/** The scan's own key among what may be chosen. */
export const SCAN = 'scan'

/** How an offer stands. */
export interface Standing {
  /** What its form makes. */
  value: Value
  /** The dataset typed, for a button that runs on one. */
  dataset: string
  /** Why the server refused the last press, until what is typed changes. */
  refused: string | undefined
  /** Whether a press is on its way to the server. */
  asking: boolean
  /** Its job, as last told: running, or the last one that ended. */
  job: Job | undefined
  /** Whether its job has been asked to stop. */
  cancelling: boolean
}

export const isOn = (job: Job | undefined): boolean =>
  job?.state === 'queued' || job?.state === 'running'

export const useWorkflows = defineStore('workflows', () => {
  const api = useApi()
  const chosen = ref(SCAN)
  /** Whether it was chosen by hand, and the choice's field is to have the focus back. */
  const moved = ref(false)
  const all = new Map<string, Standing>()

  function of(offer: Offer): Standing {
    let standing = all.get(offer.key)
    if (standing === undefined) {
      standing = shallowReactive<Standing>({
        value: initial(offer.form),
        dataset: '',
        refused: undefined,
        asking: false,
        job: undefined,
        cancelling: false,
      })
      all.set(offer.key, standing)
    }
    return standing
  }

  /** Presses `press` with what is typed; what the server refuses is kept, to be shown. */
  async function start(offer: Offer, press: Press): Promise<void> {
    const mine = of(offer)
    if (mine.asking) return
    mine.asking = true
    mine.refused = undefined
    try {
      const body = press.body(given(mine.value), mine.dataset.trim())
      mine.job = (await act(api, press.path, body as never)) as Job
      mine.cancelling = false
      // Over already, it may never be told among the active jobs.
      await settle(mine)
    } catch (e) {
      mine.refused = e instanceof Error ? e.message : String(e)
    } finally {
      mine.asking = false
    }
  }

  /** Takes the `active` jobs: `offer`'s as it goes on, whoever started it, and its end once it is
   * no longer among them. */
  async function follow(offer: Offer, active: readonly Job[]): Promise<void> {
    const mine = of(offer)
    const id = isOn(mine.job) ? mine.job?.id : undefined
    const now =
      id === undefined
        ? active.find((job) => job.name === offer.job)
        : active.find((job) => job.id === id)
    if (now !== undefined) {
      if (now.id !== mine.job?.id) mine.cancelling = false
      mine.job = now
    } else if (id !== undefined) await settle(mine)
  }

  /** Reads how `mine`'s job stands. Not read, it is read again as the active jobs are next told;
   * one the server no longer knows of can't be followed. */
  async function settle(mine: Standing): Promise<void> {
    const id = mine.job?.id
    if (id === undefined) return
    const job = await act(api, '/jobs/get', { id }).catch((e: unknown) =>
      e instanceof ApiError && e.reason === 'not_found' ? null : undefined,
    )
    if (job !== undefined && mine.job?.id === id) mine.job = job ?? undefined
  }

  /** Cancels `offer`'s job; what the server refuses is thrown. */
  async function cancel(offer: Offer): Promise<void> {
    const mine = of(offer)
    if (!mine.job || mine.cancelling) return
    mine.cancelling = true
    try {
      await act(api, '/jobs/cancel', { id: mine.job.id })
    } catch (e) {
      mine.cancelling = false
      throw e
    }
  }

  return { chosen, moved, of, start, follow, cancel }
})
