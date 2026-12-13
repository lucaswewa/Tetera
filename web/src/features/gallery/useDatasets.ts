// The projects, and one's datasets, as the server has them (P4.08a′). The projects are read now
// and then and after each change it tells, as every property is (P4.03b′). The datasets are read as
// the project is chosen, after each change, as the server is back, and whenever the project's name
// or its count changes, in case the event that told of it was dropped. They are never patched from
// an event: one missed would leave them wrong.
import { computed, type Ref } from 'vue'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import type { Project } from './datasets'
import { useReading } from '../../api/reading'

/** How often the projects are read, ms. */
const EVERY = 10_000

/** The server's projects, by name; undefined until read. */
export function useProjects() {
  const { state } = useProperty('datasets', 'projects', EVERY)
  return computed(() => state.value?.value as Project[] | undefined)
}

/** `project`'s datasets, the newest first, and why they can't be read, if they can't. */
export function useDatasets(project: Readonly<Ref<Project>>) {
  const api = useApi()
  const reading = useReading(
    () => project.value.id,
    (signal) => act(api, '/datasets/list', { project: project.value.name }, { signal }),
    { also: [() => project.value.name, () => project.value.datasets] },
  )
  return { datasets: reading.value, unread: reading.unread, read: reading.read }
}
