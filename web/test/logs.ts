// The log by hand (P4.11c): a ring of records, searched as the server searches it, after a record
// too; each record told on the logs Thing's socket, the tail, once it is open, or kept from it to
// leave a gap; the ring's state and the log's files. The search refusable in the server's words,
// or held until the test lets it go.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import {
  LEVELS,
  type Entry,
  type Level,
  type LogFile,
  type LogRecord,
} from '../src/features/logging/log'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { eventOf, fakeSockets } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** A record numbered `seq`: `message`, at `level`, from `target`, with `fields`. */
export const entry = (
  seq: number,
  message = `line ${String(seq)}`,
  level: Level = 'info',
  target = 'tetera_api::scan',
  fields?: Record<string, string>,
): Entry => ({
  seq,
  record: {
    time: new Date(Date.UTC(2026, 11, 14, 9, 0, seq % 60)).toISOString(),
    level,
    target,
    message,
    ...(fields === undefined ? {} : { fields }),
  },
})

/** A search, as the server's takes it. */
interface Search {
  level?: Level
  target?: string
  text?: string
  limit?: number
  after_seq?: number
}

/** Whether `record` is one `search` asks for, as the server decides it. */
function asked(search: Search, record: LogRecord): boolean {
  if (search.level !== undefined && LEVELS.indexOf(record.level) < LEVELS.indexOf(search.level))
    return false
  const { target, text } = search
  if (target !== undefined && record.target !== target && !record.target.startsWith(`${target}::`))
    return false
  if (text === undefined) return true
  const has = (said: string) => said.toLowerCase().includes(text.toLowerCase())
  return (
    has(record.message) || Object.entries(record.fields ?? {}).some(([k, v]) => has(k) || has(v))
  )
}

/**
 * A server whose log is as `world` has it, each call kept in `asked`; and the world the app's
 * stores need, to `provide`.
 */
export function logsWorld() {
  const calls: string[] = []
  const world = {
    /** The ring: the records it holds, oldest first. */
    ring: [] as Entry[],
    capacity: 10_000,
    /** The newest record's number, if the ring's isn't: records made but never held. */
    lastSeq: undefined as number | undefined,
    files: [] as LogFile[],
    /** Why the next search is refused, if it is. */
    refusing: undefined as string | undefined,
    /** What the answer to a search asked now waits for, if anything: each waits for the one
     * set when it was asked. */
    searchAfter: undefined as Promise<void> | undefined,
  }
  const search = (input: Search): Entry[] => {
    const found = world.ring.filter((one) => asked(input, one.record))
    const limit = input.limit ?? 200
    if (input.after_seq !== undefined)
      return found.filter((one) => one.seq > input.after_seq!).slice(0, limit)
    return found.slice(Math.max(0, found.length - limit))
  }
  const fake = fakeSockets()
  /** Tells `one` on the logs Thing's socket, as the tail does, if it is open. */
  const tell = (one: Entry) =>
    fake.opened
      .findLast((socket) => socket.url.endsWith('/logs/ws'))
      ?.tell(eventOf('record', structuredClone(one)))
  /** Makes `one`: held in the ring, and told in the tail unless `missed`. */
  const make = (one: Entry, missed = false) => {
    world.ring.push(one)
    if (!missed) tell(one)
  }
  const { api } = answering(async (request) => {
    const wait = world.searchAfter
    const path = new URL(request.url).pathname
    const body = request.method === 'GET' ? '' : await request.text()
    calls.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/logs/ring')
      return response(
        json({
          capacity: world.capacity,
          held: world.ring.length,
          dropped: 0,
          last_seq: world.lastSeq ?? world.ring.at(-1)?.seq ?? 0,
        }),
      )
    if (path === '/logs/files') return response(json(world.files))
    if (path !== '/logs/search') return response(answers.notFound as Recorded)
    // Answered as the ring was when asked, though the answer is held.
    const detail = world.refusing
    world.refusing = undefined
    const output = search(JSON.parse(body) as Search)
    await wait
    if (detail !== undefined) {
      const error = { ...answers.failed.body.error, detail }
      return response(json({ ...answers.failed.body, action: path, error }, 201))
    }
    return response(json({ ...answers.completed.body, action: path, output }, 201))
  })
  const state = shallowRef<ConnectionState>('online')
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** What each search was sent, in order. */
  const searches = () =>
    calls
      .filter((one) => one.startsWith('POST /logs/search '))
      .map((one) => JSON.parse(one.slice('POST /logs/search '.length)) as Search)
  return { world, calls, api, fake, provide, state, tell, make, searches }
}
