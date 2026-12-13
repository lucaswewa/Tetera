// The `datasets` Thing by hand (P4.08a′): the projects and their datasets as a server keeps them,
// which the test changes, each list and each dataset answered from them, held until released, or
// refused in the server's words; and its event, told by the test or not. The descriptions are
// those recorded.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { components } from '../src/api/schema'
import type { Dataset, Project } from '../src/features/gallery/datasets'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { eventOf, fakeSockets } from './sockets'
import things from './things.json'

type Change = components['schemas']['datasets_changed_data']

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** A project, its id its name's unless given. */
export const projectOf = (name: string, id = `id-${name}`): Project => ({
  id,
  name,
  created: '2026-12-12T18:00:00Z',
  datasets: 0,
})

/** A capture of one frame in project `project`, its id its name's. */
export const datasetOf = (
  project: string,
  name: string,
  given: Partial<Dataset> = {},
): Dataset => ({
  id: `id-${name}`,
  project,
  name,
  kind: 'capture',
  created: '2026-12-12T18:05:07Z',
  frames: 1,
  bytes: 1_048_576,
  path: `projects/${project}/id-${name}`,
  complete: true,
  source: null,
  ...given,
})

/** A server with the projects named, their datasets in `world.datasets`, the newest first. */
export function galleryWorld(...names: string[]) {
  const asked: string[] = []
  /** Each list's call's signal, aborted once the app has given it up. */
  const signals: AbortSignal[] = []
  const world = {
    projects: names.map((name) => projectOf(name)),
    datasets: [] as Dataset[],
    /** Why the action at a path is refused, if it is. */
    refuses: {} as Record<string, string>,
    /** Whether the lists' answers, made as they are asked for, wait for `release`. */
    holding: false,
    /** What each dataset's answer waits for, by its id, if for anything. */
    slow: {} as Record<string, Promise<void>>,
    held: [] as { project: string; go: () => void }[],
    /** Whether a call given up fails at once, as the browser's does, or is answered late. */
    heeds: false,
  }
  const counted = (one: Project) => ({
    ...one,
    datasets: world.datasets.filter(({ project }) => project === one.name).length,
  })
  /** Waits for `going`, or fails as `request` is given up, if such calls are heeded. */
  const waits = (request: Request, going: Promise<void> | undefined) =>
    new Promise<void>((go, stop) => {
      void Promise.resolve(going).then(go)
      if (!world.heeds) return
      request.signal.addEventListener('abort', () => stop(request.signal.reason as Error))
    })
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'POST' ? await request.text() : ''
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    const input = (body === '' ? {} : JSON.parse(body)) as Record<string, string>
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/datasets/projects') return response(json(world.projects.map(counted)))
    let detail = world.refuses[path]
    let output: unknown
    if (path === '/datasets/create_project') {
      const made = projectOf(input.name!)
      if (detail === undefined) world.projects = [...world.projects, made]
      output = made
    } else if (path === '/datasets/list') {
      const { project = '' } = input
      signals.push(request.signal)
      output = world.datasets.filter((one) => one.project === project)
      if (world.holding) {
        await waits(request, new Promise((go) => world.held.push({ project, go })))
      }
    } else if (path === '/datasets/get') {
      const info = world.datasets.find(({ id }) => id === input.id)
      if (info === undefined) detail ??= `not_found: no dataset ${input.id}`
      output = { info }
      await waits(request, world.slow[input.id!])
    } else {
      return response(answers.notFound as Recorded)
    }
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  })
  const state = shallowRef<ConnectionState>('online')
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** The server tells that `dataset` changed. */
  const tell = (what: Change['what'], { project, id }: Dataset) =>
    fake
      .last('datasets')
      .tell(eventOf('changed', { what, project, dataset: id, source: null } satisfies Change))
  /** Lets go the lists held of project `name`. */
  const release = (name: string) => {
    for (const { project, go } of world.held) if (project === name) go()
    world.held = world.held.filter(({ project }) => project !== name)
  }
  /** The lists asked for, by their project. */
  const lists = () =>
    asked
      .filter((one) => one.startsWith('POST /datasets/list '))
      .map((one) => (JSON.parse(one.slice(20)) as { project: string }).project)
  return { world, asked, signals, api, state, fake, provide, tell, release, lists }
}
