// The simulator by hand (P4.11b′): the sample on the stage and a target in its place, as the
// simulation Thing has them, and the status' stage and camera, which the faults change as the
// server's would. Each action refusable in the server's words, or held until the test lets it
// go; each change told on its Thing's socket once it is open, as the server observes them.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { Sample, Target, TargetKind } from '../src/features/simulator/simulator'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** A part of the status, as the server says it. */
interface Subsystem {
  name: string
  level: string
  reasons: string[]
}

/** What the status says of the stage and the camera when nothing is wrong. */
export const CALM: readonly Subsystem[] = [
  { name: 'camera', level: 'ok', reasons: ['not streaming'] },
  { name: 'stage', level: 'ok', reasons: ['idle'] },
]

/** What each fault makes the status say, as the server's words have it; a stall of the stage
 * says nothing until its next move. */
const FAULTED: Record<string, Subsystem | undefined> = {
  stage_alarm: { name: 'stage', level: 'fault', reasons: ['in alarm: home it to clear it'] },
  stage_limit: { name: 'stage', level: 'fault', reasons: ['in alarm: home it to clear it'] },
  camera_stall: { name: 'camera', level: 'fault', reasons: ['no frame for 2.0 s'] },
}

/**
 * A server whose simulator and status are as `world` has them, each call kept in `asked`; and
 * the world the app's stores need, to `provide`.
 */
export function simulationWorld() {
  const asked: string[] = []
  const world = {
    sample: { seed: 7, thickness: 4, folds: false } as Sample | null,
    target: null as Target | null,
    subsystems: CALM.map((one) => ({ ...one })) as Subsystem[],
    /** Why the next call to an action is refused, by its path, if it is. */
    refusing: {} as Record<string, string>,
    /** What an action's answer waits for, if anything. */
    answerAfter: undefined as Promise<void> | undefined,
    /** Whether the instrument is the simulator: the server describes the simulation Thing. */
    simulated: true,
    /** Which driver each device is (P5.03c″). */
    devices: { camera: 'virtual', stage: 'virtual' },
    /** Why the sample can't be read, if it can't. */
    unreadSample: undefined as string | undefined,
    /** What the Things' descriptions wait for, if anything. */
    describeAfter: undefined as Promise<void> | undefined,
  }
  const status = () => ({
    level: world.subsystems.some((one) => one.level === 'fault') ? 'fault' : 'ok',
    subsystems: world.subsystems,
    at: '2026-12-14T10:00:00Z',
  })
  const fake = fakeSockets()
  /** Tells `name` of `thing` as `value`, if its socket is open. */
  const tell = (thing: string, name: string, value: unknown) =>
    fake.opened
      .findLast((one) => one.url.endsWith(`/${thing}/ws`))
      ?.tell(valueOf(name, structuredClone(value)))
  /** The status' part `name` says `now`; told. */
  const says = (now: Subsystem) => {
    world.subsystems = world.subsystems.map((one) => (one.name === now.name ? now : one))
    tell('status', 'status', status())
  }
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
      await world.describeAfter
      const { simulation, ...rest } = things.descriptions
      return response(json(world.simulated ? { ...rest, simulation } : rest))
    }
    if (path === '/simulation/sample') {
      if (world.unreadSample !== undefined)
        return response(json({ detail: world.unreadSample, status: 500, title: 'Internal' }, 500))
      return response(json(world.sample))
    }
    if (path === '/simulation/target') return response(json(world.target))
    if (path === '/simulation/devices') return response(json(world.devices))
    if (path === '/status/status') return response(json(status()))
    if (!path.startsWith('/simulation/')) return response(answers.notFound as Recorded)
    await world.answerAfter
    if (world.refusing[path] !== undefined) return answer(path, null)
    if (path === '/simulation/load') {
      const { seed, thickness, folds } = input as unknown as Sample
      world.sample = { seed, thickness, folds }
      world.target = null
      tell('simulation', 'sample', world.sample)
      tell('simulation', 'target', null)
      return answer(path, world.sample)
    }
    if (path === '/simulation/unload') {
      world.sample = null
      world.target = null
      tell('simulation', 'sample', null)
      tell('simulation', 'target', null)
      return answer(path, null)
    }
    if (path === '/simulation/load_target') {
      const { kind, x, y } = input as { kind: TargetKind; x?: number; y?: number }
      world.target = { kind, centre: [x ?? 2_000, y ?? 2_000] }
      world.sample = null
      tell('simulation', 'target', world.target)
      tell('simulation', 'sample', null)
      return answer(path, world.target)
    }
    if (path === '/simulation/inject') {
      const faulted = FAULTED[input?.['imperfection'] as string]
      if (faulted !== undefined) says({ ...faulted })
      return answer(path, null)
    }
    if (path === '/simulation/clear') {
      says({ ...CALM[0]! })
      return answer(path, null)
    }
    return response(answers.notFound as Recorded)
  })
  const state = shallowRef<ConnectionState>('online')
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** What each action was sent, in order: its path and its body. */
  const sent = () =>
    asked
      .filter((one) => one.startsWith('POST '))
      .map((one) => {
        const [, path, ...rest] = one.split(' ')
        return [path, rest.length === 0 ? null : (JSON.parse(rest.join(' ')) as unknown)]
      })
  return { world, asked, api, fake, provide, tell, says, sent, status }
}
