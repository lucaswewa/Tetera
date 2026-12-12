// The extensions by hand (P4.07c′): what they offer the Scan tab, `workflows.run` and
// `extensions.act` each taken as a job, each request kept, or refused in the server's words; and
// the jobs, running until the test ends them, which `jobs.active` and `jobs.get` are answered from.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { Panel, Workflow } from '../src/features/workflows/offers'
import type { Job } from '../src/features/workflows/store'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { job } from './jobs'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })
const extension = { id: 'org.example.one', version: '0.1.0' }

/** A workflow that takes a name, how many, 2 if not said, and a light, on if not said: a default
 * that is an object, as a repository's workflow has. */
export const SPIRAL: Workflow = {
  id: 'one.spiral',
  summary: 'Goes round.',
  parameters: {
    type: 'object',
    properties: {
      turns: { type: 'integer', default: 2 },
      light: {
        type: 'object',
        properties: { on: { type: 'boolean' } },
        required: ['on'],
        default: { on: true },
      },
      name: { type: 'string' },
    },
    required: ['name'],
  },
  extension,
}
/** One that takes nothing. */
export const ALL: Workflow = {
  id: 'one.all',
  summary: 'All of it.',
  parameters: { type: 'object', properties: {}, additionalProperties: false },
  extension,
}

/** A panel for `tab`, with a button that runs a workflow and one that runs a node. */
export const panelFor = (tab: Panel['tab']): Panel => ({
  extension,
  id: 'one.panel',
  title: 'The panel',
  summary: 'Two buttons.',
  tab,
  form: { type: 'object', properties: { level: { type: 'number', default: 5 } } },
  actions: [
    { id: 'go', label: 'Go', summary: '', workflow: 'one.all' },
    { id: 'find', label: 'Find', summary: '', node: 'one.find' },
  ],
  results: [],
})

/** What a workflow's job gives, with a dataset made for each of `names`. */
export const gives = (...names: string[]) => ({
  result: { turns: 2 },
  datasets: names.map((name) => ({ id: `id-${name}`, name, project: 'Liver' })),
  seconds: 72,
})

export function workflowsWorld() {
  const started: [string, unknown][] = []
  const world = {
    workflows: [SPIRAL, ALL] as Workflow[],
    panels: [panelFor('scan'), panelFor('workspace')] as Panel[],
    jobs: [] as Job[],
    /** Why the action at a path is refused, if it is. */
    refuses: {} as Record<string, string>,
    /** What the next `jobs.get` waits for, its answer as it was asked. */
    held: undefined as Promise<void> | undefined,
  }
  const active = () => world.jobs.filter((one) => ['queued', 'running'].includes(one.state))
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/workflows/catalogue') return response(json(world.workflows))
    if (path === '/extensions/panels') return response(json(world.panels))
    if (path === '/jobs/active') return response(json(active()))
    if (request.method !== 'POST') return response(answers.notFound as Recorded)
    const asked = (await request.json()) as { id?: string; workflow?: string }
    started.push([path, asked])
    const why =
      world.refuses[path] ??
      (path === '/jobs/get' && !world.jobs.some((one) => one.id === asked.id)
        ? 'not_found: no such job'
        : undefined)
    if (why !== undefined) {
      const error = { ...answers.failed.body.error, detail: why }
      return response(json({ ...answers.failed.body, action: path, error }, 201))
    }
    let output = world.jobs.find((one) => one.id === asked.id) ?? null
    if (path === '/workflows/run' || path === '/extensions/act') {
      output = job({ name: `workflow ${asked.workflow ?? 'one.all'}`, state: 'queued' })
      world.jobs.push(output)
    }
    if (path === '/jobs/get') {
      const { held } = world
      world.held = undefined
      await held
    }
    return response(json({ ...answers.completed.body, action: path, output }, 201))
  })
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: {
      state: shallowRef<ConnectionState>('online'),
      start: () => undefined,
    },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** Changes the newest job, or job `id`, and tells the active ones. */
  function tell(given: Partial<Job>, id = world.jobs.at(-1)?.id): void {
    world.jobs = world.jobs.map((one) => (one.id === id ? { ...one, ...given } : one))
    fake.last('jobs').tell(valueOf('active', active()))
  }
  /** What was asked at `path`, each as it came. */
  const asked = (path: string) => started.filter(([at]) => at === path).map(([, body]) => body)
  return { world, asked, provide, tell }
}
