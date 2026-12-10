// Calls answered as the server answered them, recorded in `answers.json` (P4.03a): a fake
// fetch for the client's tests.
import { expect } from 'vitest'
import { Api } from '../src/api/client'
import { ApiError } from '../src/api/errors'

/** An answer as the server gave it. */
export interface Recorded {
  status: number
  type: string
  body: unknown
}

/** `answer` as a fetch answers it. */
export function response(answer: Recorded): Response {
  const text = typeof answer.body === 'string' ? answer.body : JSON.stringify(answer.body)
  return new Response(text, { status: answer.status, headers: { 'content-type': answer.type } })
}

/** An API whose every call `answer` answers, each request kept in `asked`. */
export function answering(answer: (request: Request) => Recorded | Promise<Response>) {
  const asked: Request[] = []
  const api = new Api('http://tetera.test', async (request) => {
    asked.push(request)
    const given = answer(request)
    return given instanceof Promise ? given : response(given)
  })
  return { api, asked }
}

/** A fetch that answers nothing until its request is aborted, then rejects as fetch does. */
export function silent(request: Request): Promise<Response> {
  return new Promise((_, reject) => {
    const stop = () => reject(request.signal.reason as Error)
    if (request.signal.aborted) stop()
    else request.signal.addEventListener('abort', stop)
  })
}

/** What `promise` fails with, as an `ApiError`. */
export async function failure(promise: Promise<unknown>): Promise<ApiError> {
  const error = await promise.then(
    () => undefined,
    (e: unknown) => e,
  )
  expect(error).toBeInstanceOf(ApiError)
  return error as ApiError
}
