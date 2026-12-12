// The objective and the light by hand (P4.06c): the catalogue, as a server gave it, and the
// objective fitted, which the test sets and the objective's socket tells; `fitted` written and
// `remove` invoked, each kept, or refused in the server's words. The light's capabilities, as a
// server gave them, and its state, which its socket tells; its `on`, `intensity` and
// `colour_temperature` written, each kept, or refused. The descriptions are those recorded.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })
const taken = (): Recorded => ({ status: 201, type: 'application/json', body: null })

/** The shipped catalogue, as a server gave it. */
export const CATALOGUE = [
  ['5x', 5, 0.14, 34],
  ['10x', 10, 0.28, 33.5],
  ['20x', 20, 0.42, 20],
  ['50x', 50, 0.55, 13],
].map(([name, magnification, na, distance]) => ({
  name: name as string,
  model: `Mitutoyo M Plan Apo ${String(magnification)}X`,
  magnification: magnification as number,
  numerical_aperture: na as number,
  working_distance_mm: distance as number,
}))

/** The virtual light's capabilities, as a server gave them. */
export const LIGHT = {
  model: 'Tetera virtual light',
  channels: [
    {
      name: 'transmitted',
      dimmable: true,
      colour_temperature_k: { min: 2_700, max: 6_500 } as { min: number; max: number } | null,
    },
  ],
}

/** The light's settings, each a property of its own, as `PUT /illumination/<name>` writes them,
 * by the state's field each sets. */
const LIGHT_SETTINGS: Record<string, string> = {
  on: 'on',
  intensity: 'intensity',
  colour_temperature: 'colour_temperature_k',
}

/**
 * A server whose objective and light are as `world` has them, each call kept in `asked`; and
 * the world the app's stores need, to `provide`.
 */
export function opticsWorld() {
  const asked: string[] = []
  const world = {
    catalogue: structuredClone(CATALOGUE),
    /** The objective fitted, by name; null for none. */
    fitted: '20x' as string | null,
    /** Whether `current` can't be read: the objective fitted isn't known. */
    unknown: false,
    capabilities: structuredClone(LIGHT),
    light: { on: true, intensity: 1, colour_temperature_k: 3_200 as number | null },
    /** Each write and `remove`, as it came: the property, or `remove`, and its value. */
    written: [] as [string, unknown][],
    /** Why the next write, by its property, or `remove`, is refused, if it is. */
    refusing: {} as Record<string, string>,
  }
  const current = () => world.catalogue.find((o) => o.name === world.fitted) ?? null
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    asked.push(`${request.method} ${path}`)
    const refusal = (name: string) => {
      const why = world.refusing[name]
      delete world.refusing[name]
      return why
    }
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/objective/catalogue') return response(json(world.catalogue))
    if (path === '/objective/current')
      return response(world.unknown ? (answers.notFound as Recorded) : json(current()))
    if (path === '/objective/fitted' && request.method === 'PUT') {
      const name = (await request.json()) as string
      world.written.push(['fitted', name])
      const why = refusal('fitted')
      if (why !== undefined) return response(json({ detail: why }, 422))
      world.fitted = name
      return response(taken())
    }
    if (path === '/objective/remove' && request.method === 'POST') {
      world.written.push(['remove', null])
      const why = refusal('remove')
      if (why !== undefined) {
        const error = { ...answers.failed.body.error, detail: why }
        return response(json({ ...answers.failed.body, action: path, error }, 201))
      }
      world.fitted = null
      return response(json({ ...answers.completed.body, action: path, output: null }, 201))
    }
    if (path === '/illumination/capabilities') return response(json(world.capabilities))
    if (path === '/illumination/state') return response(json(world.light))
    const setting = path.slice('/illumination/'.length)
    const field = LIGHT_SETTINGS[setting]
    if (path.startsWith('/illumination/') && field !== undefined && request.method === 'PUT') {
      const value: unknown = await request.json()
      world.written.push([setting, value])
      const why = refusal(setting)
      if (why !== undefined) return response(json({ detail: why }, 422))
      world.light = { ...world.light, [field]: value }
      return response(taken())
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
  /** The objective's socket and the light's, opened by the server. */
  const objectiveSocket = () => fake.last('objective')
  const lightSocket = () => fake.last('illumination')
  /** The sockets tell the objective fitted, and the light's state, as the world has them. */
  const tellObjective = () => objectiveSocket().tell(valueOf('current', current()))
  const tellLight = () => lightSocket().tell(valueOf('state', world.light))
  return {
    world,
    asked,
    api,
    state,
    fake,
    provide,
    objectiveSocket,
    lightSocket,
    tellObjective,
    tellLight,
  }
}
