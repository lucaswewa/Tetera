// The extensions by hand (P4.11b″): each installed one's state and manifest, and what this start
// did with it, as the extensions Thing keeps them; what the next start will do, and what waits,
// made from them as the server makes them, a manifest unread once its removal is asked. Each
// action refusable in the server's words, or held until the test lets it go; the settings' reads
// counted, as their restart lists what waits.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type {
  About,
  Does,
  Installed,
  Pending,
  Planned,
} from '../src/features/extensions/extensions'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** One extension as the server keeps it: its state, its manifest, and this start's plan of it. */
export interface Kept {
  id: string
  state: NonNullable<Installed['state']> | null
  about: About | null
  /** What this start did with it: none if it was installed since. */
  now?: Omit<Planned, 'id'>
}

/** The fixture's manifest, as the server reads it. */
export const ARTIFACTS: About = {
  name: 'Artifacts',
  publisher: 'Example',
  license: 'MIT',
  description: 'Makes the artifacts its parameters say.',
  extension_api: '^1.1',
  kind: 'rust',
  nodes: ['fixture.makes'],
  workflows: ['fixture.keeps'],
  panels: [],
  permissions: [],
}

/** An extension loaded by this start, enabled, as `about` says. */
export const loaded = (id: string, about: About, version = '0.1.0'): Kept => ({
  id,
  state: { version, sha256: `${id}-sha`, enabled: true, remove: false },
  about,
  now: { version, does: 'load', why: null },
})

/** What the next start does with `one`. */
const nextOf = (one: Kept): Installed['next'] => {
  const version = one.state?.version ?? '0.0.0'
  if (one.state === null) return { version, does: 'failed', why: "its state can't be read" }
  const does: Does = one.state.remove ? 'removed' : one.state.enabled ? 'load' : 'disabled'
  return { version, does, why: null }
}

/**
 * A server whose extensions are as `world` has them, each call kept in `asked`; and the world the
 * app's stores need, to `provide`.
 */
export function extensionsWorld() {
  const asked: string[] = []
  const world = {
    extensions: [] as Kept[],
    /** Why the next call to an action is refused, by its path, if it is. */
    refusing: {} as Record<string, string>,
    /** What an action's answer waits for, if anything. */
    answerAfter: undefined as Promise<void> | undefined,
    /** Why each of the extensions' properties can't be read, if it can't. */
    unread: {} as Partial<Record<'installed' | 'plan' | 'pending', string>>,
  }
  const installed = (): Installed[] =>
    world.extensions.map((one) => ({
      id: one.id,
      state: one.state,
      about: one.state?.remove === true ? null : one.about,
      next: nextOf(one),
    }))
  const plan = (): Planned[] =>
    world.extensions.flatMap((one) => (one.now ? [{ id: one.id, ...one.now }] : []))
  const pending = (): Pending[] =>
    world.extensions.flatMap((one) => {
      const next = nextOf(one)
      const now = one.now ?? null
      const same = now !== null && now.version === next.version && now.does === next.does
      return same ? [] : [{ id: one.id, now, next }]
    })
  /** An action's answer: its output, or its refusal in the server's words. */
  const answer = (path: string, output: unknown) => {
    const detail = world.refusing[path]
    delete world.refusing[path]
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  }
  const read = (property: 'installed' | 'plan' | 'pending', value: () => unknown) => {
    const detail = world.unread[property]
    return response(
      detail === undefined ? json(value()) : json({ detail, status: 500, title: 'Internal' }, 500),
    )
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'GET' ? '' : await request.text()
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/extensions/installed') return read('installed', installed)
    if (path === '/extensions/plan') return read('plan', plan)
    if (path === '/extensions/pending') return read('pending', pending)
    if (path === '/settings/settings') return response(json({ restart_needed: [] }))
    if (!['/extensions/enable', '/extensions/disable', '/extensions/remove'].includes(path))
      return response(answers.notFound as Recorded)
    await world.answerAfter
    if (world.refusing[path] !== undefined) return answer(path, null)
    const { id } = JSON.parse(body) as { id: string }
    const one = world.extensions.find((each) => each.id === id)
    if (one?.state === undefined || one.state === null) {
      world.refusing[path] = `not_found: no extension \`${id}\` is installed`
      return answer(path, null)
    }
    if (path === '/extensions/enable') one.state = { ...one.state, enabled: true, remove: false }
    if (path === '/extensions/disable') one.state = { ...one.state, enabled: false }
    if (path === '/extensions/remove') one.state = { ...one.state, remove: true }
    return answer(path, one.state)
  })
  const state = shallowRef<ConnectionState>('online')
  const fake = fakeSockets()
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
  /** How many times `path` was read. */
  const reads = (path: string) => asked.filter((one) => one === `GET ${path}`).length
  return { world, asked, api, fake, provide, sent, reads, installed, plan, pending }
}
