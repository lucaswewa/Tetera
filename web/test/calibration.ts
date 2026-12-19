// Calibration by hand (P4.11b): the objective fitted, its versions and the one in use, the steps
// as the server makes them from it, the jobs as the jobs Thing keeps them, and the simulator's
// target and devices; beside a camera that isn't the simulator's, the flat's first place by hand
// makes no version, and its second is next (P5.04a). Each routine starts a queued job, and ends as the test says, a success making the next
// version with its part; a version chosen; the colour chart loaded and unloaded; each refusable
// in the server's words, and each change told on its Thing's socket once it is open, as the
// server observes them.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import {
  PARTS,
  type CalibrationSet,
  type Job,
  type Part,
  type Target,
} from '../src/features/calibration/wizard'
import answers from './answers.json'
import { OBJECTIVES, type Objective } from './camera'
import { answering, response, type Recorded } from './fetch'
import { job } from './jobs'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** A pixel at the sample, µm, and the camera's angle, as the 20× objective's calibration finds
 * them on the simulator. */
export const PIXEL = 0.3446
export const ANGLE = 0.6

const measured = (version: number, at: string) => ({ at, version, report: null })

/** What a routine adds to a set, made by `version` at `at`. */
function partFor(part: Part, version: number, at: string): Partial<CalibrationSet> {
  const when = measured(version, at)
  const file = { sites: 1, layout: 'rgb' } as unknown
  if (part === 'dark') {
    const dark = {
      exposure_ms: 10,
      gain: 1,
      mode: 1,
      binning: { x: 1, y: 1 },
      file,
      measured: when,
    }
    return { darks: [dark, { ...dark, mode: 0 }] } as Partial<CalibrationSet>
  }
  if (part === 'flat') return { flat: { file, measured: when } } as Partial<CalibrationSet>
  if (part === 'pixel_size') {
    const geometry = {
      pixel_um: PIXEL,
      angle_deg: ANGLE,
      camera_to_stage: [
        [PIXEL, 0],
        [0, PIXEL],
      ],
      measured: when,
    }
    return { geometry }
  }
  const colour = {
    white_balance: [1.42, 1, 1.51],
    ccm: [
      [1, 0, 0],
      [0, 1, 0],
      [0, 0, 1],
    ],
    error: 2.37,
    measured: when,
  }
  return { colour } as Partial<CalibrationSet>
}

/** Version `version` of `objective`'s calibration, made at `at`, with `parts`, each measured by
 * it. */
export function setOf(
  objective: string,
  version: number,
  parts: readonly Part[],
  at = '2026-12-14T09:00:00Z',
): CalibrationSet {
  const set = {
    objective,
    version,
    created: at,
    darks: [],
    flat: null,
    geometry: null,
    colour: null,
  } as unknown as CalibrationSet
  for (const part of parts) Object.assign(set, partFor(part, version, at))
  return set
}

/** The words the server gives a step: the app shows its own. */
export const serversFirst = (part: Part) => `The server's words for ${part}.`

/**
 * A server whose calibration, jobs and simulator are as `world` has them, each call kept in
 * `asked`; and the world the app's stores need, to `provide`.
 */
export function calibrationWorld() {
  const asked: string[] = []
  const world = {
    objective: OBJECTIVES['20x'] as Objective | null,
    sets: [] as CalibrationSet[],
    /** Each objective's version chosen, by its name: its newest when not. */
    chosen: {} as Record<string, number>,
    jobs: [] as Job[],
    target: null as Target | null,
    /** Why the next call to an action is refused, by its path, if it is. */
    refusing: {} as Record<string, string>,
    /** Why the steps can't be read, if they can't. */
    unreadSteps: undefined as string | undefined,
    /** What a routine's answer waits for, if anything. */
    startAfter: undefined as Promise<void> | undefined,
    /** Whether the instrument is the simulator: the server describes the simulation Thing. */
    simulated: true,
    /** The devices' drivers, as `simulation.devices` gives them (P5.03c″). */
    devices: { camera: 'virtual', stage: 'virtual' },
    /** Whether the flat's first place is taken by hand, its second next (P5.04a). */
    secondPlace: false,
    /** Whether the steps end with one of a part the app doesn't know. */
    unknownStep: false,
    /** What the next list of the jobs waits for once made, if anything. */
    listAfter: undefined as Promise<void> | undefined,
    /** Whether the jobs' socket tells a routine's job as it starts: one told may be missed. */
    tellsStarts: true,
  }
  /** The objective's set in use: the version chosen, or its newest. */
  const current = (): CalibrationSet | null => {
    const name = world.objective?.name
    if (name === undefined) return null
    const own = world.sets.filter((set) => set.objective === name)
    const version = world.chosen[name] ?? Math.max(0, ...own.map((set) => set.version))
    return own.find((set) => set.version === version) ?? null
  }
  const has = (set: CalibrationSet | null, part: Part) => {
    if (set === null) return false
    if (part === 'dark') return set.darks.length > 0
    if (part === 'flat') return set.flat !== null && set.flat !== undefined
    if (part === 'pixel_size') return set.geometry !== null && set.geometry !== undefined
    return set.colour !== null && set.colour !== undefined
  }
  const steps = () => [
    ...PARTS.map((part) => ({
      part,
      action: `calibration/${part}`,
      first: serversFirst(part),
      done: has(current(), part),
      second_place: part === 'flat' && world.secondPlace,
    })),
    ...(world.unknownStep
      ? [{ part: 'focus', action: 'calibration/focus', first: 'focus', done: false }]
      : []),
  ]
  const going = () => world.jobs.filter((one) => ['queued', 'running'].includes(one.state))
  const fake = fakeSockets()
  /** Tells `name` of `thing` as `value`, if its socket is open. */
  const tell = (thing: string, name: string, value: unknown) =>
    fake.opened
      .findLast((one) => one.url.endsWith(`/${thing}/ws`))
      ?.tell(valueOf(name, structuredClone(value)))
  const tellActive = () => tell('jobs', 'active', going())
  /** An action's answer: its output, or its refusal in the server's words. */
  const answer = (path: string, output: unknown) => {
    const detail = world.refusing[path]
    delete world.refusing[path]
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'GET' ? '' : await request.text()
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    const input = (body === '' ? {} : JSON.parse(body)) as Record<string, unknown> | null
    if (path === '/thing_descriptions/') {
      const { simulation, ...rest } = things.descriptions
      return response(json(world.simulated ? { ...rest, simulation } : rest))
    }
    if (path === '/objective/current') return response(json(world.objective))
    if (path === '/calibration/steps') {
      if (world.unreadSteps !== undefined)
        return response(json({ detail: world.unreadSteps, status: 500, title: 'Internal' }, 500))
      return response(json(steps()))
    }
    if (path === '/calibration/current') return response(json(current()))
    if (path === '/calibration/sets') return response(json(world.sets))
    if (path === '/jobs/active') return response(json(going()))
    if (path === '/jobs/list') {
      const limit = (input?.['limit'] as number | undefined) ?? 50
      const listed = structuredClone([...world.jobs].reverse().slice(0, limit))
      const wait = world.listAfter
      world.listAfter = undefined
      await wait
      return answer(path, listed)
    }
    if (path === '/jobs/cancel') {
      const found = world.jobs.find((one) => one.id === input?.['id'])
      if (found !== undefined && world.refusing[path] === undefined) found.cancel_requested = true
      return answer(path, found)
    }
    const routine = PARTS.find((part) => path === `/calibration/${part}`)
    if (routine !== undefined) {
      await world.startAfter
      if (world.refusing[path] !== undefined) return answer(path, null)
      const started = job({ name: `calibration ${routine}`, state: 'queued' })
      world.jobs.push(started)
      if (world.tellsStarts) tellActive()
      return answer(path, structuredClone(started))
    }
    if (path === '/calibration/choose') {
      const { objective, version } = input as { objective: string; version: number }
      if (world.refusing[path] === undefined) world.chosen[objective] = version
      return answer(path, current())
    }
    if (path === '/simulation/target') return response(json(world.target))
    if (path === '/simulation/devices') return response(json(world.devices))
    if (path === '/simulation/load_target') {
      const loaded = { kind: input?.['kind'], centre: [2_000, 2_000] } as Target
      if (world.refusing[path] === undefined) {
        world.target = loaded
        tell('simulation', 'target', loaded)
      }
      return answer(path, loaded)
    }
    if (path === '/simulation/unload') {
      if (world.refusing[path] === undefined) {
        world.target = null
        tell('simulation', 'target', null)
      }
      return answer(path, null)
    }
    return response(answers.notFound as Recorded)
  })
  /** Job `one` goes on: `running`, `progress` of the way, saying `message`. */
  const run = (one: Job, progress = 0, message = '') => {
    Object.assign(one, { state: 'running', progress, message })
    tellActive()
  }
  /** Job `one` ends as `state`: a success makes the objective's next version, the current with
   * its part, in use from now. */
  const end = (one: Job, state: 'succeeded' | 'failed' | 'cancelled', error?: string) => {
    Object.assign(one, { state, progress: 1, error: error ?? null })
    const part = PARTS.find((each) => one.name === `calibration ${each}`)
    const name = world.objective?.name
    // The flat's first place by hand makes no version: its second is next (P5.04a).
    const byHand = world.devices.camera !== 'virtual' && world.devices.stage === 'virtual'
    if (state === 'succeeded' && part === 'flat' && byHand && !world.secondPlace) {
      world.secondPlace = true
      tellActive()
      return
    }
    if (part === 'flat' && state === 'succeeded') world.secondPlace = false
    if (state === 'succeeded' && part !== undefined && name !== undefined) {
      const was = current()
      const version = Math.max(0, ...world.sets.map((set) => set.version)) + 1
      const at = `2026-12-14T10:${String(version).padStart(2, '0')}:00Z`
      const kept = PARTS.filter((each) => each !== part && has(was, each))
      const next = setOf(name, version, [], at)
      // What it kept keeps who measured it.
      for (const each of kept) Object.assign(next, partFor(each, was!.version, was!.created))
      Object.assign(next, partFor(part, version, at))
      world.sets.push(next)
      delete world.chosen[name]
    }
    tellActive()
  }
  /** The jobs the world started, by their part, newest last. */
  const started = (part: Part) => world.jobs.filter((one) => one.name === `calibration ${part}`)
  const state = shallowRef<ConnectionState>('online')
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** What each action was sent, in order: its path and its body. */
  const sent = () =>
    asked
      .filter((one) => one.startsWith('POST ') && !one.includes('/jobs/list'))
      .map((one) => {
        const [, path, ...rest] = one.split(' ')
        return [path, rest.length === 0 ? null : (JSON.parse(rest.join(' ')) as unknown)]
      })
  return { world, asked, api, fake, provide, tell, tellActive, run, end, started, sent, current }
}
