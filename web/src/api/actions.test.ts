// @vitest-environment node
// Actions on a hand-turned clock (P4.03a): followed with growing waits, their output or their
// failure, and the caller's abort cancelling the invocation on the server, unless it has ended.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import answers from '../../test/answers.json'
import { act, cancel, follow, start, type Invocation } from './actions'
import { answering, failure, silent, type Recorded } from '../../test/fetch'

/** The invocation the server answered a start with, recorded. */
const started = answers.started.body as Invocation
const id = started.id
const at = `/action_invocations/${id}`

/** The started invocation, as a look at it answers while it runs. */
const running: Recorded = {
  ...answers.completed,
  body: { ...answers.started.body, status: 'running' },
}

/** `answer`, its invocation's id the started one's. */
function as(answer: Recorded): Recorded {
  return { ...answer, body: { ...(answer.body as object), id } }
}

beforeEach(() => {
  vi.useFakeTimers()
})

afterEach(() => {
  vi.useRealTimers()
})

describe('an action followed', () => {
  it('is looked at first after 50 ms, each wait half as long again, up to 1 s', async () => {
    const looked: number[] = []
    const { api, asked } = answering((request) => {
      if (request.method === 'POST') return answers.started
      looked.push(Date.now())
      return looked.length < 11 ? running : answers.completed
    })
    const from = Date.now()
    const output = act(api, '/camera/start_streaming', null)
    await vi.runAllTimersAsync()
    expect(await output).toBe(null)
    const waits = looked.map((t, i) => t - (looked[i - 1] ?? from))
    expect(waits).toEqual([50, 75, 113, 169, 253, 380, 570, 854, 1000, 1000, 1000])
    const looks = asked.filter((request) => request.method === 'GET')
    expect(looks.every((request) => request.url === `http://tetera.test${at}`)).toBe(true)
    expect(vi.getTimerCount()).toBe(0)
  })

  it('posts its input, and ends with its output', async () => {
    const position = { position: { x: 1, y: 2, z: 3 } }
    const done = { ...answers.completed, body: { ...answers.completed.body, output: position } }
    const { api, asked } = answering((request) =>
      request.method === 'POST' ? answers.started : done,
    )
    const output = act(api, '/stage/move_to', { x: 1, y: 2, z: 3 })
    await vi.runAllTimersAsync()
    expect(await output).toEqual(position)
    expect(asked[0]?.url).toBe('http://tetera.test/stage/move_to')
    expect(await asked[0]?.json()).toEqual({ x: 1, y: 2, z: 3 })
  })

  it('needs no look when it had ended by its answer', async () => {
    const { api, asked } = answering(() => ({ ...answers.started, body: answers.completed.body }))
    expect(await act(api, '/camera/start_streaming', null)).toBe(null)
    expect(asked.map((request) => request.method)).toEqual(['POST'])
  })

  it('is refused at its start for an input the server refuses', async () => {
    const { api } = answering(() => answers.invalidInput)
    const input = { x: 'far' } as unknown as { x: number; y: number; z: number }
    const error = await failure(start(api, '/stage/move_to', input))
    expect(error.kind).toBe('invalid')
    expect(error.fields.map((field) => field.path)).toEqual([['x']])
  })
})

describe('an action that ends other than completed', () => {
  it("fails with its problem's detail, the instrument's reason, and the invocation", async () => {
    const { api } = answering((request) =>
      request.method === 'POST' ? answers.started : as(answers.failed),
    )
    const ending = failure(act(api, '/camera/start_streaming', null))
    await vi.runAllTimersAsync()
    const error = await ending
    expect([error.kind, error.status, error.reason]).toEqual(['failed', 500, 'busy'])
    expect(error.message).toBe('busy: the camera is streaming already')
    expect(error.body).toMatchObject({ status: 'error', id })
  })

  it('is cancelled when someone else cancelled it', async () => {
    const { api } = answering((request) =>
      request.method === 'POST' ? answers.started : as(answers.cancelled),
    )
    const ending = failure(act(api, '/camera/start_streaming', null))
    await vi.runAllTimersAsync()
    expect((await ending).kind).toBe('cancelled')
  })

  it('fails as a look fails, with no cancel, when its caller has not given up', async () => {
    const fault = { status: 500, type: 'text/plain', body: 'gone wrong' }
    const { api, asked } = answering((request) =>
      request.method === 'POST' ? answers.started : fault,
    )
    const ending = failure(act(api, '/camera/start_streaming', null))
    await vi.runAllTimersAsync()
    expect((await ending).kind).toBe('server')
    expect(asked.map((request) => request.method)).not.toContain('DELETE')
  })
})

describe("the caller's abort", () => {
  it('while waiting, looks once more, cancels it on the server, and is aborted', async () => {
    const { api, asked } = answering((request) =>
      request.method === 'POST'
        ? answers.started
        : request.method === 'GET'
          ? running
          : answers.cancel,
    )
    const caller = new AbortController()
    const ending = failure(act(api, '/camera/start_streaming', null, { signal: caller.signal }))
    await vi.advanceTimersByTimeAsync(50 + 30)
    caller.abort()
    const error = await ending
    expect(error.kind).toBe('aborted')
    expect(asked.map((request) => request.method)).toEqual(['POST', 'GET', 'GET', 'DELETE'])
    expect(asked[3]?.url).toBe(`http://tetera.test${at}`)
    await vi.runAllTimersAsync()
    expect(asked).toHaveLength(4)
  })

  it('while waiting, leaves one that has ended meanwhile as it is, and is aborted', async () => {
    let looks = 0
    const { api, asked } = answering((request) =>
      request.method === 'GET' ? (++looks === 1 ? running : answers.completed) : answers.cancel,
    )
    const caller = new AbortController()
    const ending = failure(follow(api, started, { signal: caller.signal }))
    await vi.advanceTimersByTimeAsync(50 + 30)
    caller.abort()
    expect((await ending).kind).toBe('aborted')
    expect(asked.map((request) => request.method)).toEqual(['GET', 'GET'])
  })

  it('while looking, cancels the invocation on the server too', async () => {
    let looks = 0
    const { api, asked } = answering((request) =>
      request.method === 'GET' ? (++looks === 1 ? silent(request) : running) : answers.cancel,
    )
    const caller = new AbortController()
    const ending = failure(follow(api, started, { signal: caller.signal }))
    await vi.advanceTimersByTimeAsync(50)
    caller.abort()
    expect((await ending).kind).toBe('aborted')
    expect(asked.map((request) => request.method)).toEqual(['GET', 'GET', 'DELETE'])
  })

  it('cancels it when the last look finds no server', async () => {
    const { api, asked } = answering((request) =>
      request.method === 'GET' ? Promise.reject(new TypeError('fetch failed')) : answers.cancel,
    )
    const ending = failure(follow(api, started, { signal: AbortSignal.abort() }))
    expect((await ending).kind).toBe('aborted')
    expect(asked.map((request) => request.method)).toEqual(['GET', 'DELETE'])
  })

  it('is aborted still when the cancel itself finds no server', async () => {
    const { api } = answering((request) =>
      request.method === 'DELETE' ? Promise.reject(new TypeError('fetch failed')) : running,
    )
    const ending = failure(follow(api, started, { signal: AbortSignal.abort() }))
    expect((await ending).kind).toBe('aborted')
  })
})

describe('a cancel', () => {
  it('leaves an invocation that has ended, or is gone, as it is', async () => {
    for (const answer of [answers.cancel, answers.notCancellable, answers.unknownInvocation]) {
      await expect(cancel(answering(() => answer).api, id)).resolves.toBeUndefined()
    }
  })

  it("fails with the server's fault", async () => {
    const fault = { status: 500, type: 'text/plain', body: 'gone wrong' }
    expect((await failure(cancel(answering(() => fault).api, id))).kind).toBe('server')
  })
})
