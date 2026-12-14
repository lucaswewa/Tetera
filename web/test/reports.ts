// The `reports` Thing by hand (P4.10d‴): its templates, Tetera's own, read from the file the server
// ships, and those saved, which the test changes; each answered as the server gives it, held until
// let go, or refused in the server's words; saved, as the server refuses it, or kept; and deleted.
// The descriptions are the ones recorded. And (P4.10d⁗) the projects and their datasets, a report
// made of one a job, which the test moves along, telling the active jobs, and cancels; a dataset's
// results; and its artifacts, its reports among them.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { Dataset, Project } from '../src/features/gallery/datasets'
import type { Artifact } from '../src/features/gallery/details'
import type { Job } from '../src/features/reports/made'
import type { Listed } from '../src/features/reports/library'
import type { Template } from '../src/features/reports/template'
import STOCK from '../../crates/tetera-api/src/reports/stock.json'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { job } from './jobs'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** Tetera's own templates, as the server ships them, in its order. */
export const STOCK_TEMPLATES = STOCK as Template[]

/** A template of the user's, saved at `changed`. */
export const savedOf = (template: Template, changed = '2026-12-14T09:05:07Z') => ({
  template,
  listed: {
    name: template.name,
    summary: template.summary,
    stock: false,
    created: changed,
    changed,
  } as Listed,
})

/** Report `id` of dataset `dataset`, named `name`, its page kept as `report.html` unless told. */
export const reportArtifact = (
  dataset: string,
  id: string,
  name: string,
  files = ['report.html'],
): Artifact => ({
  info: {
    id,
    dataset,
    kind: 'report',
    name,
    summary: '',
    frame: null,
    created: '2026-12-14T09:05:07Z',
    maker: { extension: null, version: '0.1.0', id: 'reports.make', parameters: {} },
    key: null,
    about: {},
    files: files.map((path) => ({ path: `artifacts/${id}/${path}`, kind: 'report', bytes: 1_024 })),
  },
  downloads: files.map((path) => `/api/v1/datasets/${dataset}/files/artifacts/${id}/${path}`),
})

export function reportsWorld() {
  const asked: string[] = []
  const world = {
    /** The templates: Tetera's own in the server's order, then any saved. */
    templates: STOCK_TEMPLATES.map((template) => ({
      template,
      listed: { name: template.name, summary: template.summary, stock: true } as Listed,
    })),
    /** Why a template can't be read, by its name, if it can't. */
    refuses: {} as Record<string, string>,
    /** What a template's answer waits for, by its name, if for anything. */
    slow: {} as Record<string, Promise<void>>,
    /** Why saving or deleting is refused, if it is: else as the server refuses a stock name. */
    refusesSaving: undefined as string | undefined,
    /** What a save's answer waits for, if anything. */
    saveAfter: undefined as Promise<void> | undefined,
    projects: [] as Project[],
    /** What the projects' answer waits for, if anything. */
    projectsAfter: undefined as Promise<void> | undefined,
    datasets: [] as Dataset[],
    /** Why the datasets' lists can't be read, if they can't; and what each list's answer waits
     * for, in turn, if anything. */
    refusesLists: undefined as string | undefined,
    listsAfter: [] as Promise<void>[],
    /** Why a report is refused, by its dataset's id. */
    refusesMake: {} as Record<string, string>,
    /** The reports' jobs, by their id. */
    jobs: {} as Record<string, Job>,
    /** How a report's job stands by the time it is first read, if it isn't as it was made. */
    ends: undefined as Partial<Job> | undefined,
    /** Why a cancel is refused, if it is; and why a job can't be read, if it can't. */
    refusesCancel: undefined as string | undefined,
    refusesJob: undefined as string | undefined,
    /** Each dataset's results, by its id. */
    results: {} as Record<string, Dataset[]>,
    /** Each dataset's artifacts, by its id; and why they can't be read, if they can't. */
    artifacts: {} as Record<string, Artifact[]>,
    refusesArtifacts: undefined as string | undefined,
    /** What the artifacts' answer waits for, if anything. */
    artifactsAfter: undefined as Promise<void> | undefined,
  }
  /** An action's answer: its output, or its refusal in the server's words. */
  const answer = (path: string, output: unknown, detail?: string) => {
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  }
  const named = (name: string) => world.templates.findIndex(({ listed }) => listed.name === name)
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'POST' ? await request.text() : ''
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/datasets/projects') {
      await world.projectsAfter
      return response(json(world.projects))
    }
    if (path === '/datasets/list') {
      const { project } = JSON.parse(body) as { project: string }
      await world.listsAfter.shift()
      const listed = world.datasets.filter((one) => one.project === project)
      return answer(path, listed, world.refusesLists)
    }
    if (path === '/pipeline/results') {
      const { dataset } = JSON.parse(body) as { dataset: string }
      const results = (world.results[dataset] ?? []).map((one) => ({
        output: 'image',
        dataset: one,
        provenance: {},
      }))
      return answer(path, results)
    }
    if (path === '/datasets/artifacts') {
      const { id } = JSON.parse(body) as { id: string }
      await world.artifactsAfter
      return answer(path, world.artifacts[id] ?? [], world.refusesArtifacts)
    }
    if (path === '/reports/make') {
      const { template, dataset } = JSON.parse(body) as { template: string; dataset: string }
      const why = world.refusesMake[dataset]
      if (why !== undefined) return answer(path, null, why)
      const made = job({ kind: 'compute', name: `report ${template}`, state: 'queued' })
      world.jobs[made.id] = { ...made, ...world.ends }
      return answer(path, made)
    }
    if (path === '/jobs/get') {
      const { id } = JSON.parse(body) as { id: string }
      const found = world.jobs[id]
      return answer(
        path,
        found,
        world.refusesJob ?? (found ? undefined : `not_found: no job ${id}`),
      )
    }
    if (path === '/jobs/cancel') {
      const { id } = JSON.parse(body) as { id: string }
      const found = world.jobs[id]
      if (world.refusesCancel !== undefined || found === undefined)
        return answer(path, null, world.refusesCancel ?? `not_found: no job ${id}`)
      // Queued, it is cancelled at once; running, it is asked to stop at its next block.
      world.jobs[id] =
        found.state === 'queued'
          ? { ...found, state: 'cancelled', cancel_requested: true }
          : { ...found, cancel_requested: true }
      return answer(path, world.jobs[id])
    }
    if (path === '/reports/templates')
      return response(json(world.templates.map(({ listed }) => listed)))
    if (path === '/reports/save_template') {
      const { template } = JSON.parse(body) as { template: Template }
      await world.saveAfter
      const at = named(template.name)
      const why =
        world.refusesSaving ??
        (world.templates[at]?.listed.stock
          ? `invalid_argument: template "${template.name}" is Tetera's own: save yours under another name`
          : undefined)
      if (why !== undefined) return answer(path, null, why)
      const saved = savedOf(template)
      if (at === -1) world.templates.push(saved)
      else world.templates[at] = saved
      return answer(path, saved.listed)
    }
    if (path === '/reports/delete_template') {
      const { name } = JSON.parse(body) as { name: string }
      const why =
        world.refusesSaving ??
        (world.templates[named(name)]?.listed.stock
          ? `invalid_argument: template "${name}" is Tetera's own, and stays`
          : undefined)
      if (why !== undefined) return answer(path, null, why)
      world.templates.splice(named(name), 1)
      return answer(path, null)
    }
    if (path !== '/reports/get_template') return response(answers.notFound as Recorded)
    const { name } = JSON.parse(body) as { name: string }
    await world.slow[name]
    const found = world.templates[named(name)]
    const detail =
      world.refuses[name] ?? (found ? undefined : `not_found: no template named "${name}"`)
    return answer(path, found?.template, detail)
  })
  const state = shallowRef<ConnectionState>('online')
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** The templates asked for, by name. */
  const opened = () =>
    asked
      .filter((one) => one.startsWith('POST /reports/get_template '))
      .map((one) => (JSON.parse(one.slice(27)) as { name: string }).name)
  /** The templates saved, each as it was sent. */
  const saved = () =>
    asked
      .filter((one) => one.startsWith('POST /reports/save_template '))
      .map((one) => (JSON.parse(one.slice(28)) as { template: Template }).template)
  /** The reports asked for, each as it was sent. */
  const made = () =>
    asked
      .filter((one) => one.startsWith('POST /reports/make '))
      .map((one) => JSON.parse(one.slice(19)) as { template: string; dataset: string })
  /** The jobs asked to stop, by their id. */
  const cancelled = () =>
    asked
      .filter((one) => one.startsWith('POST /jobs/cancel '))
      .map((one) => (JSON.parse(one.slice(18)) as { id: string }).id)
  /** Job `id` moved along as `given`, and the active jobs told: those queued and running. */
  const move = (id: string, given: Partial<Job>) => {
    world.jobs[id] = { ...world.jobs[id]!, ...given }
    const active = Object.values(world.jobs).filter(({ state }) =>
      ['queued', 'running'].includes(state),
    )
    fake.last('jobs').tell(valueOf('active', active))
  }
  return { world, asked, api, state, fake, provide, opened, saved, made, cancelled, move }
}
