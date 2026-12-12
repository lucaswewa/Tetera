// The camera Thing by hand (P4.05a′): whether it streams, which the test sets and its socket
// tells, and `start_streaming` and `stop_streaming` answered from it, the descriptions recorded;
// and the app's world around it, a connection the test sets and sockets it answers. The preview
// Thing's statistics region is written to it, each value kept, or refused in its words; its
// statistics are told by its socket (P4.05b′).
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/**
 * A server whose camera streams while `streaming`, each call kept in `asked`; and the world the
 * app's stores need, to `provide`. `refusing` makes the next start or stop refused in its words;
 * `holding` holds their answers, and the statistics region's, until `release`.
 */
export function cameraWorld(streaming = true) {
  const asked: string[] = []
  const world = {
    streaming,
    refusing: undefined as string | undefined,
    holding: false,
    held: [] as (() => void)[],
    /** Each statistics region written, as it came. */
    regions: [] as unknown[],
    /** Why the next statistics region written is refused, if it is. */
    refusingRegion: undefined as string | undefined,
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    asked.push(`${request.method} ${path}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/camera/streaming') return response(json(world.streaming))
    if (path === '/preview/statistics') return response(json(null))
    if (path === '/preview/statistics_region' && request.method === 'PUT') {
      world.regions.push(await request.json())
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      const refusal = world.refusingRegion
      world.refusingRegion = undefined
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      return response({ status: 201, type: 'application/json', body: null })
    }
    if (path === '/camera/start_streaming' || path === '/camera/stop_streaming') {
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      const refusal = world.refusing
      world.refusing = undefined
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      world.streaming = path === '/camera/start_streaming'
      return response(json({ ...answers.completed.body, output: null }, 201))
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
  /** The camera's socket, opened by the server. */
  const socket = () => fake.last('camera')
  /** The preview's socket, opened by the server. */
  const previewSocket = () => fake.last('preview')
  /** The socket tells whether the camera streams, as the server has it now. */
  const tell = () => socket().tell(valueOf('streaming', world.streaming))
  /** Lets the held answers go. */
  const release = () => {
    world.holding = false
    for (const go of world.held.splice(0)) go()
  }
  return { world, asked, api, state, fake, provide, socket, previewSocket, tell, release }
}
