// The jobs Thing by hand (P4.04b′): the jobs as a server keeps them, which the test changes,
// `jobs.active`, `jobs.list` and `jobs.cancel` answered from them, the descriptions recorded; and
// the app's world around it, a connection the test sets and sockets it answers.
import { shallowRef } from 'vue'
import type { ConnectionState } from '../src/api/connection'
import { CONNECTION } from '../src/api/connection'
import { API } from '../src/api/client'
import { SOCKETS } from '../src/api/sockets'
import type { Job } from '../src/features/jobs/jobs'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { eventOf, fakeSockets, valueOf } from './sockets'
import things from './things.json'

let made = 0

/** A job, running unless told; each made has the next id, so ids sort as the server's do. */
export function job(given: Partial<Job> = {}): Job {
  made += 1
  return {
    id: `job-${String(made).padStart(4, '0')}`,
    kind: 'hardware',
    name: 'scan',
    state: 'running',
    progress: 0,
    message: '',
    log: [],
    result: null,
    error: null,
    cancel_requested: false,
    vram: 0,
    created: '2026-12-11T09:05:07Z',
    started: null,
    finished: null,
    ...given,
  }
}

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** An action's invocation, ended with `output` as it is started. */
const done = (output: unknown): Recorded => json({ ...answers.completed.body, output }, 201)

const ACTIVE: readonly string[] = ['queued', 'running']

/**
 * A server keeping `jobs`, oldest first, each call kept in `asked`; and the world the app's
 * stores need, to `provide`. `refusing` makes the next cancel refused in its words; `holding`
 * holds the list's answers until `release`; `unread` descriptions are refused before one is read.
 */
export function jobsWorld(jobs: Job[] = [], first: ConnectionState = 'online') {
  const asked: string[] = []
  const world = {
    jobs,
    asked,
    refusing: undefined as string | undefined,
    held: [] as (() => void)[],
    holding: false,
    unread: 0,
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'POST' ? await request.text() : ''
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') {
      if (world.unread === 0) return response(json(things.descriptions))
      world.unread -= 1
      return response(answers.notFound as Recorded)
    }
    if (path === '/jobs/active')
      return response(json(world.jobs.filter((j) => ACTIVE.includes(j.state))))
    if (path === '/jobs/list') {
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      const { limit } = JSON.parse(body) as { limit?: number }
      return response(done([...world.jobs].reverse().slice(0, limit ?? 50)))
    }
    if (path === '/jobs/cancel') {
      const refusal = world.refusing
      world.refusing = undefined
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      const { id } = JSON.parse(body) as { id: string }
      const found = world.jobs.find((j) => j.id === id)
      if (found !== undefined) found.cancel_requested = true
      return response(done(found))
    }
    return response(answers.notFound as Recorded)
  })
  const state = shallowRef<ConnectionState>(first)
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** The jobs socket, opened by the server. */
  const socket = () => fake.last('jobs')
  /** The socket tells the active jobs as the server has them now. */
  const tellActive = () =>
    socket().tell(
      valueOf(
        'active',
        world.jobs.filter((j) => ACTIVE.includes(j.state)),
      ),
    )
  /** The socket tells job `one` changed. */
  const tellChanged = (one: Job) => socket().tell(eventOf('changed', one))
  /** Lets the held list answers go. */
  const release = () => {
    world.holding = false
    for (const go of world.held.splice(0)) go()
  }
  return { world, api, state, fake, provide, socket, tellActive, tellChanged, release }
}
