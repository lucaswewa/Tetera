// Covers: src/api/, test/answers.json
// The typed client against a real server (P4.03a, ADR-0039): an action followed to its end, a
// refused write's fields, an abort cancelling an action on the server, and the answers the
// unit tests were given still the server's.

import { readFileSync } from 'node:fs'
import { act, follow, start, type Invocation } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { ApiError } from '../src/api/errors.ts'
import { expect, test } from './fixtures.ts'

interface Recorded {
  call: string
  status: number
  type: string
  body: unknown
}

/** The answers the unit tests were given, recorded from a server like these. */
const answers = JSON.parse(
  readFileSync(new URL('../test/answers.json', import.meta.url), 'utf8'),
) as Record<string, Recorded>

/** What `promise` fails with, as an `ApiError`. */
async function failure(promise: Promise<unknown>): Promise<ApiError> {
  const error = await promise.then(
    () => undefined,
    (e: unknown) => e,
  )
  expect(error).toBeInstanceOf(ApiError)
  return error as ApiError
}

/**
 * Where `have` differs in shape from `want`: each JSON type, each object's keys, and an
 * array's items as its first's; an empty array is any array.
 */
function unlike(want: unknown, have: unknown, at = 'body'): string[] {
  const kind = (v: unknown) => (v === null ? 'null' : Array.isArray(v) ? 'array' : typeof v)
  if (kind(want) !== kind(have)) return [`${at}: ${kind(want)} recorded, ${kind(have)} now`]
  if (Array.isArray(want) && Array.isArray(have)) {
    return want.length === 0 || have.length === 0 ? [] : unlike(want[0], have[0], `${at}[0]`)
  }
  if (kind(want) !== 'object') return []
  const [w, h] = [want as Record<string, unknown>, have as Record<string, unknown>]
  const keys = [...new Set([...Object.keys(w), ...Object.keys(h)])]
  return keys.flatMap((key) =>
    key in w && key in h ? unlike(w[key], h[key], `${at}.${key}`) : [`${at}.${key}: in one only`],
  )
}

/** The answer to `call`, "METHOD /path [JSON]", as the recorder kept it. */
async function answer(url: string, call: string): Promise<Recorded> {
  const [method = 'GET', path = '/', ...rest] = call.split(' ')
  const body = rest.length > 0 ? rest.join(' ') : undefined
  const headers = body === undefined ? undefined : { 'content-type': 'application/json' }
  const response = await fetch(url + path, { method, headers, body })
  const text = await response.text()
  const type = response.headers.get('content-type') ?? ''
  return {
    call,
    status: response.status,
    type,
    body: type.includes('json') ? JSON.parse(text) : text,
  }
}

/** `recorded`'s call made again, its answer the same in status, type and shape. */
async function again(url: string, recorded: Recorded): Promise<Recorded> {
  const now = await answer(url, recorded.call)
  expect([now.status, now.type], recorded.call).toEqual([recorded.status, recorded.type])
  expect(unlike(recorded.body, now.body), recorded.call).toEqual([])
  return now
}

/** The invocation `id` once `ended` says so. */
async function until(url: string, id: string, ended: (status: string) => boolean) {
  let now: Recorded | undefined
  await expect
    .poll(async () => {
      now = await answer(url, `GET /action_invocations/${id}`)
      return ended((now.body as Invocation).status)
    })
    .toBe(true)
  return now as Recorded
}

const ENDED = (status: string) => ['completed', 'error', 'cancelled'].includes(status)

test("the answers the unit tests were given are still the server's", async ({ server }) => {
  const url = server.url
  const plain = ['read', 'written', 'refusedValue', 'missingFields', 'notFound', 'readOnly']
  for (const name of [...plain, 'invalidInput', 'unknownInvocation', 'mediaMissing']) {
    await again(url, answers[name] as Recorded)
  }
  const started = await again(url, answers.started as Recorded)
  const id = (started.body as Invocation).id
  const completed = await until(url, id, ENDED)
  expect(unlike(answers.completed?.body, completed.body)).toEqual([])
  const cancelled = await answer(url, `DELETE /action_invocations/${id}`)
  expect(cancelled.status).toBe(answers.notCancellable?.status)
  expect(unlike(answers.notCancellable?.body, cancelled.body)).toEqual([])
  const twice = (await answer(url, (answers.started as Recorded).call)).body as Invocation
  const failed = await until(url, twice.id, ENDED)
  expect(unlike(answers.failed?.body, failed.body)).toEqual([])
  const move = await answer(url, 'POST /stage/move_to {"x":90000,"y":2000,"z":1002,"speed":100}')
  const moving = (move.body as Invocation).id
  const running = await until(url, moving, (status) => status === 'running')
  expect(unlike(answers.running?.body, running.body)).toEqual([])
  const cancel = await answer(url, `DELETE /action_invocations/${moving}`)
  expect([cancel.status, cancel.body]).toEqual([answers.cancel?.status, answers.cancel?.body])
  const ended = await until(url, moving, ENDED)
  expect(unlike(answers.cancelled?.body, ended.body)).toEqual([])
})

test('an action is followed to its end, its output read', async ({ server }) => {
  const api = new Api(server.url)
  expect(await act(api, '/camera/start_streaming', null)).toBeNull()
  expect(await api.read('/camera/streaming')).toBe(true)
  const busy = await failure(act(api, '/camera/start_streaming', null))
  expect([busy.kind, busy.reason, busy.message]).toEqual([
    'failed',
    'busy',
    'busy: the camera is streaming already',
  ])
  const position = await act(api, '/stage/move_to', { x: 2100, y: 2000, z: 1002 })
  expect(position.position.x).toBeCloseTo(2100, 0)
  await act(api, '/camera/stop_streaming', null)
  expect(await api.read('/camera/streaming')).toBe(false)
})

test('a refused write gives the fields the server named', async ({ server }) => {
  const api = new Api(server.url)
  const value = { red: 1.5 } as { red: number; green: number; blue: number }
  const missing = await failure(api.write('/camera/white_balance', value))
  expect([missing.kind, missing.status]).toEqual(['invalid', 422])
  expect(missing.fields.map((field) => [field.path, field.type])).toEqual([
    [['green'], 'missing'],
    [['blue'], 'missing'],
  ])
  const refused = await failure(api.write('/camera/exposure', 50_000))
  expect(refused.fields).toEqual([
    { path: [], message: 'the camera exposes 0.1 to 10000 ms, not 50000', type: 'value_error' },
  ])
  await api.write('/camera/exposure', 20)
  expect(await api.read('/camera/exposure')).toBe(20)
})

test('an abort cancels the action on the server, and the stage stops', async ({ server }) => {
  const api = new Api(server.url)
  const caller = new AbortController()
  const far = { x: 90_000, y: 2_000, z: 1_002, speed: 100 }
  const moving = failure(act(api, '/stage/move_to', far, { signal: caller.signal }))
  await expect.poll(() => api.read('/stage/moving')).toBe(true)
  caller.abort()
  expect((await moving).kind).toBe('aborted')
  // The server is the test's own: its one move is ours.
  const listed = (await api.fetcher.GET('/stage/move_to')).data ?? []
  expect(listed).toHaveLength(1)
  const ended = await until(server.url, listed[0]?.id ?? '', ENDED)
  expect((ended.body as Invocation).status).toBe('cancelled')
  // The stage's properties are read every 10 ms: they may show the move a moment after it ended.
  await expect.poll(() => api.read('/stage/moving')).toBe(false)
  expect((await api.read('/stage/position')).x).toBeLessThan(far.x)
})

test('an action given up before its first look is cancelled too', async ({ server }) => {
  const api = new Api(server.url)
  const invocation = await start(api, '/stage/move_to', {
    x: 90_000,
    y: 2_000,
    z: 1_002,
    speed: 100,
  })
  const error = await failure(follow(api, invocation, { signal: AbortSignal.abort() }))
  expect(error.kind).toBe('aborted')
  const ended = await until(server.url, invocation.id, ENDED)
  expect((ended.body as Invocation).status).toBe('cancelled')
})
