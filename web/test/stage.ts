// The stage Thing by hand (P4.06b): its position, state, alarm and speed, which the test sets
// and its socket tells; its capabilities, as a server gave them; `move_to`, `move_by`, `jog`,
// `stop_jog`, `home` and `halt` answered, each kept with its input, refused in the server's words when the test says, or held
// until released; its speed written to it, or refused, and reset; and the objective fitted and
// its calibration, for the image's ways (P4.06c″). The descriptions are those recorded.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import answers from './answers.json'
import type { calibrationFor, Objective } from './camera'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })
/** A JSON answer as its text: a string sent as one, which `response` would send bare. */
const text = (body: unknown): Recorded => json(JSON.stringify(body))

/** The virtual stage's capabilities, as a server gave them. */
export const STAGE = {
  model: 'Tetera virtual stage (grblHAL-like)',
  axes: [
    {
      axis: 'x',
      travel: { min: 0, max: 100_000 },
      max_speed: 20_000,
      acceleration: 200_000,
    },
    { axis: 'y', travel: { min: 0, max: 75_000 }, max_speed: 20_000, acceleration: 200_000 },
    { axis: 'z', travel: { min: 0, max: 10_000 }, max_speed: 2_000, acceleration: 20_000 },
  ],
  resolution: 0.3125,
  home: { x: 0, y: 0, z: 0 },
}

/** Where the virtual stage starts. */
export const START = { x: 2_000, y: 2_000, z: 1_002 }

/** The actions answered, by their paths. */
const ACTIONS = [
  '/stage/move_to',
  '/stage/move_by',
  '/stage/jog',
  '/stage/stop_jog',
  '/stage/home',
  '/stage/halt',
]

/**
 * A server whose stage is as `world` has it, each call kept in `asked`, each action's input in
 * `invoked`; and the world the app's stores need, to `provide`. `refusing` makes the next
 * action, by its path, end in an error in its words; `holding` holds the actions' answers until
 * `release`.
 */
export function stageWorld() {
  const asked: string[] = []
  const world = {
    position: { ...START },
    state: 'idle',
    alarm: null as string | null,
    speed: 5_000,
    /** Its capabilities; none, and they aren't found. */
    capabilities: structuredClone(STAGE) as typeof STAGE | undefined,
    /** Each action invoked, as it came: its path and input. */
    invoked: [] as [string, unknown][],
    /** Why the next invocation of an action is refused, by its path, if it is. */
    refusing: {} as Record<string, string>,
    /** Why the next write of the speed is refused, if it is. */
    refusingSpeed: undefined as string | undefined,
    holding: false,
    held: [] as (() => void)[],
    /** The objective fitted, in full, and its calibration set; null for none. */
    objective: null as Objective | null,
    calibration: null as ReturnType<typeof calibrationFor> | null,
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    asked.push(`${request.method} ${path}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/stage/capabilities')
      return response(
        world.capabilities === undefined
          ? (answers.notFound as Recorded)
          : json(world.capabilities),
      )
    if (path === '/objective/current') return response(json(world.objective))
    if (path === '/calibration/current') return response(json(world.calibration))
    if (path === '/stage/position') return response(json(world.position))
    if (path === '/stage/state') return response(text(world.state))
    if (path === '/stage/alarm') return response(text(world.alarm))
    if (path === '/stage/speed' && request.method === 'GET') return response(json(world.speed))
    if (path === '/stage/speed' && request.method === 'PUT') {
      const value = (await request.json()) as number
      const refusal = world.refusingSpeed
      world.refusingSpeed = undefined
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      world.speed = value
      return response({ status: 201, type: 'application/json', body: null })
    }
    if (path === '/stage/speed/reset' && request.method === 'POST') {
      world.speed = 5_000
      return response(json(null))
    }
    if (ACTIONS.includes(path) && request.method === 'POST') {
      const text = await request.text()
      world.invoked.push([path, text === '' ? null : JSON.parse(text)])
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      const refusal = world.refusing[path]
      delete world.refusing[path]
      if (refusal !== undefined) {
        const error = { ...answers.failed.body.error, detail: refusal }
        return response(json({ ...answers.failed.body, action: path, error }, 201))
      }
      return response(json({ ...answers.completed.body, action: path, output: null }, 201))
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
  /** The stage's socket, opened by the server. */
  const socket = () => fake.last('stage')
  /** The socket tells `property`, as the world has it now. */
  const tell = (property: 'position' | 'state' | 'alarm' | 'speed') =>
    socket().tell(valueOf(property, world[property]))
  /** Lets the held answers go. */
  const release = () => {
    world.holding = false
    for (const go of world.held.splice(0)) go()
  }
  return { world, asked, api, state, fake, provide, socket, tell, release }
}
