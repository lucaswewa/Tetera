// The projects, and one's datasets, as the server has them (P4.08a′). The projects are read now
// and then and after each change it tells, as every property is (P4.03b′). The datasets are read as
// the project is chosen, after each change, as the server is back, and whenever the project's name
// or its count changes, in case the event that told of it was dropped. They are never patched from
// an event: one missed would leave them wrong. An answer about a project left meanwhile is let go.
import { computed, onScopeDispose, shallowRef, watch, type Ref } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useProperty, useThings } from '../../api/live'
import type { Dataset, Project } from './datasets'

/** How often the projects are read, ms. */
const EVERY = 10_000

/** The server's projects, by name; undefined until read. */
export function useProjects() {
  const { state } = useProperty('datasets', 'projects', EVERY)
  return computed(() => state.value?.value as Project[] | undefined)
}

/** `project`'s datasets, the newest first, and why they can't be read, if they can't. */
export function useDatasets(project: Readonly<Ref<Project | undefined>>) {
  const api = useApi()
  const things = useThings()
  const connection = useConnection()
  /** What was read last, and of which project. */
  const held = shallowRef<{ of: string; datasets: readonly Dataset[] }>()
  /** Why the last read of one couldn't be done. */
  const refused = shallowRef<{ of: string; why: string }>()
  let reading: { of: string; again: boolean; stop: AbortController } | undefined

  /** Reads them again: at once, or after the read on its way, if that is of the same project. */
  async function read(): Promise<void> {
    const of = project.value?.id
    if (reading !== undefined && reading.of === of) {
      reading.again = true
      return
    }
    reading?.stop.abort()
    reading = undefined
    if (of === undefined) return
    const mine = { of, again: false, stop: new AbortController() }
    reading = mine
    do {
      mine.again = false
      try {
        const input = { project: project.value?.name ?? '' }
        const datasets = await act(api, '/datasets/list', input, { signal: mine.stop.signal })
        if (reading !== mine) return
        held.value = { of, datasets }
        refused.value = undefined
      } catch (e) {
        if (reading !== mine) return
        refused.value = { of, why: e instanceof Error ? e.message : String(e) }
      }
    } while (mine.again)
    reading = undefined
  }

  let leave: (() => void) | undefined
  let gone = false
  void things
    .load()
    .then(() => {
      if (!gone) leave = things.thing('datasets')?.onEvent('changed', () => void read())
    })
    .catch(() => undefined)
  onScopeDispose(() => {
    gone = true
    leave?.()
    reading?.stop.abort()
    reading = undefined
  })

  watch(
    [() => project.value?.id, () => project.value?.name, () => project.value?.datasets],
    () => void read(),
    { immediate: true },
  )
  watch(connection.state, (now) => {
    if (now === 'online') void read()
  })

  /** What is kept of the project shown, and not of the one before it. */
  const ofIt = <T extends { of: string }>(kept: T | undefined) =>
    kept?.of === project.value?.id ? kept : undefined
  return {
    datasets: computed(() => ofIt(held.value)?.datasets),
    unread: computed(() => ofIt(refused.value)?.why),
    read,
  }
}
