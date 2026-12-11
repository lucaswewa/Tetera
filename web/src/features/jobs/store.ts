// The jobs (P4.04b′, Q6): those running and queued, as `jobs.active` says, kept by its socket;
// and the last ten ended, read again from `jobs.list` each time an event says a job ended, a job
// leaves the active list, or the server is Online again. Neither is patched from the events: one
// event missed would leave it wrong until the next (OScope's W4.1), and the server drops an
// event when five wait to be sent. Followed from the first time the server is Online.
import { defineStore } from 'pinia'
import { computed, shallowRef, watch } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useThings } from '../../api/live'
import { hasEnded, isJob, lastEnded, LISTED, readJobs, type Ended } from './jobs'

/** The Thing, its property and its event. */
export const JOBS = { thing: 'jobs', property: 'active', event: 'changed' } as const

export const useJobs = defineStore('jobs', () => {
  const api = useApi()
  const things = useThings()
  const connection = useConnection()
  /** The last ten ended, newest first; undefined until first read. */
  const ended = shallowRef<readonly Ended[] | undefined>(undefined)
  let following = false
  let reading: Promise<void> | undefined
  let again = false

  /** Reads the ended jobs again: one read at a time, and one more after it if asked meanwhile.
   * A read that fails leaves them as they were, until the next. */
  function readEnded(): Promise<void> {
    if (reading !== undefined) {
      again = true
      return reading
    }
    reading = (async () => {
      do {
        again = false
        try {
          ended.value = lastEnded(readJobs(await act(api, '/jobs/list', { limit: LISTED })) ?? [])
        } catch {
          // Kept as they were.
        }
      } while (again)
    })().finally(() => (reading = undefined))
    return reading
  }

  /** Follows the active jobs and their events, once the Things' descriptions are read; again
   * after a failure. */
  function follow() {
    following = true
    void things
      .load()
      .then(() => {
        const thing = things.thing(JOBS.thing)
        thing?.follow(JOBS.property)
        thing?.onEvent(JOBS.event, (event) => {
          if (isJob(event.data) && hasEnded(event.data)) void readEnded()
        })
        void readEnded()
      })
      .catch(() => (following = false))
  }

  watch(
    () => connection.state.value === 'online',
    (online) => {
      if (!online) return
      if (following) void readEnded()
      else follow()
    },
    { immediate: true },
  )

  const state = computed(() => things.thing(JOBS.thing)?.properties[JOBS.property])
  /** Those running and queued, oldest first; undefined without a server. */
  const active = computed(() => {
    const held = state.value
    if (connection.state.value === 'lost' || held === undefined || held.stale) return undefined
    return readJobs(held.value)
  })

  // A job gone from the active list has ended, though its event may have been dropped.
  watch(
    () => active.value?.map((job) => job.id),
    (now, before) => {
      if (now !== undefined && before?.some((id) => !now.includes(id)) === true) void readEnded()
    },
  )

  /** Asks the server to cancel job `id`; what it refuses is thrown. */
  async function cancel(id: string): Promise<void> {
    await act(api, '/jobs/cancel', { id })
  }

  return { active, ended, cancel, readEnded }
})
