// The scan's world by hand (P4.07a): `scan.preview` answered with the plan the test gives for what
// was asked, or refused in the server's words, each request kept, or held until released; and what
// a plan is made from, the stage, the camera, the objective and its calibration, which the test
// sets and their sockets tell; and the projects, one made or refused in the server's words, and
// the disks (P4.07a″); and a scan run (P4.07b), its job and each step as the test has them told.
// The descriptions are those recorded.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { components } from '../src/api/schema'
import type { Plan, PlanRequest } from '../src/features/scan/form'
import type { Running } from '../src/features/scan/run'
import type { Disk } from '../src/features/scan/warnings'
import answers from './answers.json'
import { CAPABILITIES, CONFIGURED, OBJECTIVES, type calibrationFor, type Objective } from './camera'
import { answering, response, type Recorded } from './fetch'
import { job } from './jobs'
import { fakeSockets, valueOf } from './sockets'
import { STAGE, START } from './stage'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })
type Project = components['schemas']['datasets_projects_value'][number]

/** The action at `path` refused, saying `why`. */
const refused = (path: string, why: string) => {
  const error = { ...answers.failed.body.error, detail: why }
  return response(json({ ...answers.failed.body, action: path, error }, 201))
}

/** What makes up a plan's time, as a server gave it. */
const TIMING = {
  report_ms: 15,
  settle_ms: 50,
  frame_ms: 217,
  write_ms: 9.2,
  switch_ms: 700,
  autofocus_ms: 9_200,
}

/** A plan of `pattern`, `across` by `down`, taking `seconds`, as a server gives one: an area's
 * tiles 100 by 60 µm apart from where the stage starts, every other row backwards; a z pattern's
 * planes 1 µm apart, rising from there. */
export function planOf(
  pattern: PlanRequest['pattern'],
  [across, down]: [number, number],
  seconds: number,
): Plan {
  return {
    pattern,
    positions: Array.from({ length: across * down }, (_, i) => {
      const row = Math.floor(i / across)
      const along = row % 2 === 0 ? i % across : across - 1 - (i % across)
      return pattern.kind === 'snake'
        ? { x: START.x + 100 * along, y: START.y + 60 * row, z: START.z }
        : { x: START.x, y: START.y, z: START.z + i }
    }),
    grid: [across, down],
    field: [109.44, 72.96],
    estimate_s: seconds,
    timing: TIMING,
  }
}

/** Job `j1`'s scan of `plan` at its `index`th tile, from 0, as the server tells it; with `null`,
 * at none of them. */
export function stepOf(plan: Plan, index: number | null, told: Partial<Running> = {}): Running {
  const of = plan.positions.length
  const tile = index === null ? null : { index, of, planned: plan.positions[index]! }
  const message = index === null ? 'written' : `tile ${index + 1} of ${of}`
  return { job: 'j1', done: (index ?? of) / of, message, tile, paused: false, ...told }
}

/** Job `j1`, a scan. */
export const scanJob = (given: Parameters<typeof job>[0] = {}) =>
  job({ id: 'j1', kind: 'hardware', name: 'scan', state: 'running', ...given })

/**
 * A server that plans scans as `world` has it, each call kept in `asked` and each plan's request
 * in `planned`; and the world the app's stores need, to `provide`. `holding` holds the plans until
 * `release`, which lets the `n`th go. Each scan's request is kept in `started`.
 */
export function scanWorld() {
  const asked: string[] = []
  const planned: PlanRequest[] = []
  const started: unknown[] = []
  /** Each plan's call's signal, aborted once the app has given it up. */
  const signals: AbortSignal[] = []
  const world = {
    position: { ...START },
    configured: { ...CONFIGURED } as typeof CONFIGURED | null,
    objective: OBJECTIVES['20x'] as Objective | null,
    calibration: null as ReturnType<typeof calibrationFor> | null,
    /** The plan made of a request, or why it can't be. */
    plan: ((request) => planOf(request.pattern, [1, 1], 1)) as (
      request: PlanRequest,
    ) => Plan | string,
    projects: [] as Project[],
    /** Why a project can't be made, if it can't. */
    unmade: undefined as string | undefined,
    disks: [
      { role: 'data', path: '/data', total: 2 ** 40, free: 2 ** 39 },
      { role: 'scratch', path: '/scratch', total: 2 ** 40, free: 2 ** 39 },
    ] as Disk[],
    /** The scan's job, as it stands; none, and the server knows of none. */
    job: scanJob() as ReturnType<typeof job> | undefined,
    /** The running scan's plan. */
    running: null as Plan | null,
    /** Why the action at a path is refused, if it is. */
    refuses: {} as Record<string, string>,
    /** What each path's answer waits for, if for anything. */
    slow: {} as Record<string, Promise<void>>,
    holding: false,
    held: [] as (() => void)[],
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    asked.push(`${request.method} ${path}`)
    await world.slow[path]
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/stage/capabilities') return response(json(STAGE))
    if (path === '/stage/position') return response(json(world.position))
    if (path === '/camera/capabilities') return response(json(CAPABILITIES))
    if (path === '/camera/configured') return response(json(world.configured))
    if (path === '/objective/current') return response(json(world.objective))
    if (path === '/calibration/current') return response(json(world.calibration))
    if (path === '/jobs/active') return response(json([]))
    if (path === '/scan/running') return response(json(null))
    if (path === '/scan/plan') return response(json(world.running))
    if (/^\/(scan\/(scan|pause|resume)|jobs\/(get|cancel))$/.test(path)) {
      if (path === '/scan/scan') started.push(await request.json())
      const why = world.refuses[path] ?? (world.job === undefined ? 'not_found: no job j1' : '')
      if (why !== '') return refused(path, why)
      const output = path === '/scan/scan' || path === '/jobs/get' ? world.job : null
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    }
    if (path === '/system/disks') return response(json(world.disks))
    if (path === '/datasets/projects') return response(json(world.projects))
    if (path === '/datasets/create_project' && request.method === 'POST') {
      const { name } = (await request.json()) as { name: string }
      if (world.unmade !== undefined) return refused(path, world.unmade)
      const made = { id: name, name, created: '2026-12-12T18:00:00Z', datasets: 0 }
      world.projects = [...world.projects, made]
      return response(json({ ...answers.completed.body, action: path, output: made }, 201))
    }
    if (path === '/scan/preview' && request.method === 'POST') {
      const input = (await request.json()) as PlanRequest
      planned.push(input)
      signals.push(request.signal)
      const made = world.plan(input)
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      if (typeof made === 'string') return refused(path, made)
      return response(json({ ...answers.completed.body, action: path, output: made }, 201))
    }
    return response(answers.notFound as Recorded)
  })
  const state = shallowRef<ConnectionState>('online')
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** `thing`'s socket tells `property`, `value`. */
  const tell = (thing: string, property: string, value: unknown) =>
    fake.last(thing).tell(valueOf(property, value))
  /** Lets the plan held `n`th go. */
  const release = (n: number) => world.held[n]?.()
  return { world, asked, planned, started, signals, api, state, fake, provide, tell, release }
}
