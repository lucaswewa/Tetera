// @vitest-environment node
// The client against the server's own answers, recorded (P4.03a): each of its shapes of
// error, no answer, the time limit and the caller's abort.
import { afterEach, describe, expect, it, vi } from 'vitest'
import answers from '../../test/answers.json'
import { answering, failure, silent } from '../../test/fetch'

afterEach(() => {
  vi.useRealTimers()
})

describe('properties', () => {
  it('reads a value at its path', async () => {
    const { api, asked } = answering(() => answers.read)
    expect(await api.read('/camera/exposure')).toBe(10)
    expect(asked[0]?.method).toBe('GET')
    expect(asked[0]?.url).toBe('http://tetera.test/camera/exposure')
  })

  it('writes a value as JSON, which the server takes', async () => {
    const { api, asked } = answering(() => answers.written)
    await api.write('/camera/exposure', 5)
    expect(asked[0]?.method).toBe('PUT')
    expect(asked[0]?.headers.get('content-type')).toBe('application/json')
    expect(await asked[0]?.text()).toBe('5')
  })
})

describe('an answer that is not a success', () => {
  it("is invalid for a device's refusal: the whole value its field, in the device's words", async () => {
    const { api } = answering(() => answers.refusedValue)
    const error = await failure(api.write('/camera/exposure', 50_000))
    expect(error.kind).toBe('invalid')
    expect(error.status).toBe(422)
    expect(error.message).toBe('the camera exposes 0.1 to 10000 ms, not 50000')
    expect(error.fields).toEqual([
      { path: [], message: 'the camera exposes 0.1 to 10000 ms, not 50000', type: 'value_error' },
    ])
    expect(error.body).toEqual(answers.refusedValue.body)
  })

  it('is invalid with each field the checks refused, named by its place', async () => {
    const { api } = answering(() => answers.missingFields)
    const value = { red: 1.5 } as { red: number; green: number; blue: number }
    const error = await failure(api.write('/camera/white_balance', value))
    expect(error.kind).toBe('invalid')
    expect(error.fields.map((f) => [f.path, f.type])).toEqual([
      [['green'], 'missing'],
      [['blue'], 'missing'],
    ])
    expect(error.message).toBe('green: Field required; blue: Field required')
  })

  it('is refused for what is not there or not allowed, with the server’s detail', async () => {
    for (const [answer, message] of [
      [answers.notFound, 'Not Found'],
      [answers.readOnly, 'Method Not Allowed'],
      [answers.unknownInvocation, answers.unknownInvocation.body.detail],
    ] as const) {
      const error = await failure(answering(() => answer).api.read('/camera/exposure'))
      expect([error.kind, error.status, error.message]).toEqual(['refused', answer.status, message])
      expect(error.fields).toEqual([])
    }
  })

  it('is read from plain text, as the routes beside the Things answer', async () => {
    const error = await failure(answering(() => answers.mediaMissing).api.read('/camera/exposure'))
    expect([error.kind, error.status, error.message]).toEqual([
      'refused',
      404,
      'no artifact nothing',
    ])
    expect(error.body).toBe('no artifact nothing')
  })

  it("is the server's fault from 500, its problem's detail and the instrument's reason", async () => {
    const fault = { status: 500, type: 'application/json', body: answers.failed.body.error }
    const error = await failure(answering(() => fault).api.read('/camera/exposure'))
    expect([error.kind, error.status, error.reason]).toEqual(['server', 500, 'busy'])
    expect(error.message).toBe('busy: the camera is streaming already')
    expect(error.body).toEqual(fault.body)
  })

  it('says its status when the server gave no words, and has no reason it did not give', async () => {
    const bare = { status: 502, type: 'text/plain', body: '' }
    const error = await failure(answering(() => bare).api.read('/camera/exposure'))
    expect([error.kind, error.message, error.reason]).toEqual([
      'server',
      'the server answered 502',
      undefined,
    ])
    const unknown = { status: 500, type: 'text/plain', body: 'tired: of it' }
    expect((await failure(answering(() => unknown).api.read('/camera/exposure'))).reason).toBe(
      undefined,
    )
  })
})

describe('no answer', () => {
  it('is the network when the server can’t be reached, the cause kept', async () => {
    const lost = new TypeError('fetch failed')
    const { api } = answering(() => Promise.reject(lost))
    const error = await failure(api.read('/camera/exposure'))
    expect([error.kind, error.message]).toEqual(['network', "the server couldn't be reached"])
    expect(error.cause).toBe(lost)
  })

  it('is the time limit, 10 s unless told, the request stopped', async () => {
    vi.useFakeTimers()
    const { api, asked } = answering(silent)
    const read = failure(api.read('/camera/exposure'))
    // The spec's 10 s, not the constant: a test of the constant against itself holds nothing.
    await vi.advanceTimersByTimeAsync(9_999)
    expect(asked[0]?.signal.aborted).toBe(false)
    await vi.advanceTimersByTimeAsync(1)
    expect((await read).kind).toBe('timeout')
    expect(asked[0]?.signal.aborted).toBe(true)
    const told = failure(api.read('/camera/exposure', { timeLimit: 2_000 }))
    await vi.advanceTimersByTimeAsync(2_000)
    expect((await told).kind).toBe('timeout')
  })

  it("is the caller's abort, merged with the time limit, the request stopped", async () => {
    vi.useFakeTimers()
    const { api, asked } = answering(silent)
    const caller = new AbortController()
    const read = failure(api.read('/camera/exposure', { signal: caller.signal }))
    await vi.advanceTimersByTimeAsync(5_000)
    caller.abort()
    const error = await read
    expect([error.kind, error.message]).toEqual(['aborted', 'the call was given up'])
    expect(asked[0]?.signal.aborted).toBe(true)
  })

  it('is the abort at once for a caller that has already given up', async () => {
    const { api, asked } = answering(silent)
    const error = await failure(api.read('/camera/exposure', { signal: AbortSignal.abort() }))
    expect(error.kind).toBe('aborted')
    expect(asked.every((request) => request.signal.aborted)).toBe(true)
  })

  it('leaves no timer and no listener behind once a call ends', async () => {
    vi.useFakeTimers()
    const caller = new AbortController()
    const listening = vi.spyOn(caller.signal, 'removeEventListener')
    const { api } = answering(() => answers.read)
    await api.read('/camera/exposure', { signal: caller.signal })
    expect(vi.getTimerCount()).toBe(0)
    expect(listening).toHaveBeenCalledWith('abort', expect.any(Function))
  })
})
