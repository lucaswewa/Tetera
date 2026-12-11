// The instrument's status (P4.04b): the `status` Thing's `status`, which its socket tells each
// second, followed from the first time the server is Online for as long as the app runs.
// Unknown until then, while the server is Lost, and with a value it hasn't confirmed for 5 s.
import { defineStore } from 'pinia'
import { computed, watch } from 'vue'
import { useConnection } from '../../api/connection'
import { useThings } from '../../api/live'
import { readStatus, type Level } from './levels'

/** The Thing and its property. */
export const STATUS = { thing: 'status', property: 'status' } as const

export const useStatus = defineStore('status', () => {
  const things = useThings()
  const connection = useConnection()
  let following = false

  /** Follows the status, once the Things' descriptions are read; again after a failure. */
  function follow() {
    if (following) return
    following = true
    void things
      .load()
      .then(() => things.thing(STATUS.thing)?.follow(STATUS.property))
      .catch(() => (following = false))
  }

  watch(
    () => connection.state.value === 'online',
    (online) => {
      if (online) follow()
    },
    { immediate: true },
  )

  const state = computed(() => things.thing(STATUS.thing)?.properties[STATUS.property])
  /** The status as the server last said it, while it holds. */
  const status = computed(() => {
    const held = state.value
    if (connection.state.value === 'lost' || held === undefined || held.stale) return undefined
    return readStatus(held.value)
  })
  const level = computed<Level>(() => status.value?.level ?? 'unknown')

  return { status, level }
})
