// The `datasets` Thing by hand (P4.08a′): the projects and their datasets as a server keeps them,
// which the test changes, each list and each dataset answered from them, held until released, or
// refused in the server's words; and its event, told by the test or not. The descriptions are
// those recorded. Its imports and exports (P4.08c′) are jobs it keeps, which the test moves along,
// and the `jobs` Thing's `active` list it tells.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { components } from '../src/api/schema'
import type { Dataset, Project } from '../src/features/gallery/datasets'
import type { Artifact, Details, Frame, Provenance, Result } from '../src/features/gallery/details'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { job } from './jobs'
import { eventOf, fakeSockets, valueOf } from './sockets'
import things from './things.json'

type Change = components['schemas']['datasets_changed_data']
type Job = components['schemas']['jobs_active_value'][number]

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

/** What `one` holds, as `datasets.get` gives it: raw frames of 96 × 72. */
export const detailsOf = (
  one: Dataset,
  spec: Partial<Details['metadata']['spec']> = {},
): Details => ({
  info: one,
  files: [
    { path: 'image.ome.zarr', kind: 'ome-zarr', bytes: 2_048 },
    { path: 'metadata.json', kind: 'metadata', bytes: 1_024 },
  ],
  metadata: {
    id: one.id,
    created: one.created,
    spec: {
      name: one.name,
      kind: one.kind,
      format: { kind: 'bayer16', pattern: 'RGGB', significant_bits: 12 },
      width: 96,
      height: 72,
      frames: one.frames,
      pixel_size_um: 0.12,
      interval_s: 0,
      z_step_um: null,
      instrument: { camera: { exposure: 10, roi: null }, instrument: { simulated: true } },
      ...spec,
    },
    derived: null,
  },
  thumbnail: `/api/v1/datasets/${one.id}/thumbnail.jpg`,
})

/** The `index`th frame, taken 250 ms after the one before it. */
export const frameOf = (index: number, given: Partial<Frame> = {}): Frame => ({
  index,
  name: null,
  meta: {
    seq: index,
    exposure_start: 4_000_000_000 + 250_000_000 * index,
    exposure_end: 4_010_000_000 + 250_000_000 * index,
    times_estimated: false,
    line_time: null,
    exposure: 10,
    gain: 1,
    mode: 0,
    binning: { x: 1, y: 1 },
    roi: { x: 0, y: 0, width: 96, height: 72 },
    black_level: 100,
    objective: '20x',
    light: null,
    position: { x: 2_000 + index, y: 2_000, z: 1_001.8737223578239 },
    truth: null,
    dropped_before: 0,
  },
  values: null,
  ...given,
})

/** An artifact of `dataset`'s named `name`, of frame `frame` if it is of one; an image's `about`
 * as given. */
export const artifactOf = (
  dataset: Dataset,
  name: string,
  kind: Artifact['info']['kind'],
  { frame = null, about = {} }: { frame?: number | null; about?: object } = {},
): Artifact => ({
  info: {
    id: `id-${name}`,
    dataset: dataset.id,
    kind,
    name,
    summary: `the ${name}`,
    frame,
    created: dataset.created,
    maker: { extension: 'org.example.cells', version: '0.2.0', id: 'cells.count' },
    key: null,
    about,
    files: [],
  },
  downloads: [],
})

/** A recipe of two nodes as it ran, the second's version left to the server. */
export const PROVENANCE: Provenance = {
  recipe: {
    name: 'flat and stretched',
    inputs: { image: { kind: 'raw' } },
    nodes: [
      { id: 'demosaic', node: 'demosaic', version: 2, params: {}, inputs: { image: 'image' } },
      {
        id: 'look',
        node: 'stretch',
        params: { low: 0.01, high: 0.99 },
        inputs: { image: 'demosaic' },
      },
    ],
    outputs: { image: 'look' },
  },
  nodes: [
    { id: 'demosaic', node: 'demosaic', version: 2 },
    { id: 'look', node: 'stretch', version: 3 },
  ],
  inputs: { calibration: { version: 4 } },
  tetera: '0.1.0',
  backend: 'cuda',
  tiles: null,
  key: 'a1b2c3',
}

/** `one` as a result of `source`, its output `image`. */
export const resultOf = (source: Dataset, name: string): Result => ({
  output: 'image',
  dataset: datasetOf(source.project, name, { kind: 'result', source: source.id }),
  provenance: PROVENANCE,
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
    /** What each dataset holds, by its id, if it isn't the usual; its frames, artifacts and
     * results, of none unless given. */
    details: {} as Record<string, Details>,
    frames: [] as Frame[],
    artifacts: {} as Record<string, Artifact[]>,
    results: {} as Record<string, Result[]>,
    /** The jobs it has started, by their id; each import's and export's, as it was asked. */
    jobs: {} as Record<string, Job>,
    started: [] as { path: string; input: Record<string, unknown> }[],
    /** What each job is made as besides, as it is started. */
    born: {} as Partial<Job>,
    /** Whether a job's answers wait, each, until let go: a job read as it is when answered. */
    holdingJobs: false,
    heldJobs: [] as (() => void)[],
    cancelled: [] as string[],
    /** What answers the media routes, `/api/v1/…`, if anything does (P4.10c). */
    media: undefined as ((request: Request) => Response | Promise<Response>) | undefined,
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
    if (path.startsWith('/api/v1/') && world.media !== undefined) return world.media(request)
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
      else output = { ...(world.details[info.id] ?? detailsOf(info)), info }
      await waits(request, world.slow[input.id!])
    } else if (path === '/datasets/artifacts') {
      output = world.artifacts[input.id!] ?? []
    } else if (path === '/pipeline/results') {
      output = world.results[input.dataset!] ?? []
    } else if (path === '/datasets/frames') {
      const [from, count] = [Number(input.from), Number(input.count)]
      output = world.frames.slice(from, from + count)
    } else if (/^\/datasets\/(rename|delete)(_project)?$/.test(path)) {
      output = null
    } else if (path === '/datasets/import' || path === '/datasets/export') {
      world.started.push({ path, input })
      if (detail === undefined) {
        const what = path === '/datasets/import' ? `import ${input.upload}` : `export ${input.id}`
        const made = job({ kind: 'compute', name: what, state: 'queued', ...world.born })
        world.jobs[made.id] = made
        output = made
      }
    } else if (path === '/jobs/get') {
      if (world.holdingJobs) await new Promise<void>((go) => world.heldJobs.push(go))
      output = world.jobs[input.id!]
      if (output === undefined) detail ??= `not_found: no job ${input.id}`
    } else if (path === '/jobs/cancel') {
      world.cancelled.push(input.id!)
      output = null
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
  /** The server tells that `dataset` changed, or with no ID its project; a result of `source`'s. */
  const tell = (what: Change['what'], { project, id }: Dataset, source: string | null = null) =>
    fake
      .last('datasets')
      .tell(eventOf('changed', { what, project, dataset: id || null, source } satisfies Change))
  /** Job `id` moved along as `given`, and the active jobs told: those queued and running. */
  const move = (id: string, given: Partial<Job>) => {
    world.jobs[id] = { ...world.jobs[id]!, ...given }
    const active = Object.values(world.jobs).filter(({ state }) =>
      ['queued', 'running'].includes(state),
    )
    fake.last('jobs').tell(valueOf('active', active))
  }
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
  return { world, asked, signals, api, state, fake, provide, tell, move, release, lists }
}
