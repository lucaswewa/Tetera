/**
 * Actions (P4.03a, ADR-0039): posted, and answered with an invocation, 201, which is followed
 * at its address until it ends: first after 50 ms, each wait half as long again, to the
 * millisecond, up to 1 s.
 * Its output is then the action's answer; an end in `error`, or a cancel by someone else, is
 * an `ApiError`. A caller that gives up cancels the invocation on the server too, if it hasn't
 * ended meanwhile.
 */
import type { Answer, Api, Limits } from './client'
import { ApiError, ended, unanswered } from './errors'
import type { components, paths } from './schema'

/** The first wait, ms. */
export const FIRST_WAIT = 50
/** How much longer each wait is than the one before. */
export const GROWTH = 1.5
/** The longest wait, ms. */
export const LONGEST_WAIT = 1_000

type Path = keyof paths
type Json<T> = T extends { content: { 'application/json': infer V } } ? V : never

/** The paths of actions. */
export type ActionPath = {
  [P in Path]: paths[P]['post'] extends { responses: { 201: unknown } } ? P : never
}[Path]

type Post<P extends ActionPath> = NonNullable<paths[P]['post']>

/** The input the action at `P` takes: `null` for none. */
export type Input<P extends ActionPath> = Json<NonNullable<Post<P>['requestBody']>>

/** The output the action at `P` ends with. */
export type Output<P extends ActionPath> = Json<Post<P>['responses'][200]>

/** An action's invocation, as the server keeps it. */
export type Invocation = components['schemas']['Invocation']

const ENDS: readonly string[] = ['completed', 'cancelled', 'error']

/** Waits `ms`, or rejects with `signal`'s reason when it aborts first. */
function pause(ms: number, signal: AbortSignal | undefined): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted === true) return reject(signal.reason)
    const stop = () => {
      clearTimeout(timer)
      reject(signal?.reason)
    }
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', stop)
      resolve()
    }, ms)
    signal?.addEventListener('abort', stop, { once: true })
  })
}

/** Posts `input` to the action at `path`: the invocation the server answers with. */
export function start<P extends ActionPath>(
  api: Api,
  path: P,
  input: Input<P>,
  limits?: Limits,
): Promise<Invocation> {
  // openapi-fetch's own types can't follow a path that is itself a type's parameter.
  const post = (signal: AbortSignal) =>
    api.fetcher.POST(path as never, { body: input, signal } as never) as Promise<Answer<Invocation>>
  return api.call(post, limits)
}

/** The invocation `id`, as it is now. */
export function invocation(api: Api, id: string, limits?: Limits): Promise<Invocation> {
  const params = { path: { id } }
  return api.call(
    (signal) => api.fetcher.GET('/action_invocations/{id}', { params, signal }),
    limits,
  )
}

/** Cancels the invocation `id`; one that has already ended, or is gone, is left as it is. */
export async function cancel(api: Api, id: string, limits?: Limits): Promise<void> {
  const params = { path: { id } }
  try {
    await api.call(
      (signal) => api.fetcher.DELETE('/action_invocations/{id}', { params, signal }),
      limits,
    )
  } catch (e) {
    // teta-wot answers 503 for an invocation that has ended, 404 for one it no longer keeps.
    if (e instanceof ApiError && (e.status === 503 || e.status === 404)) return
    throw e
  }
}

/**
 * Follows `started` until it ends: its output, or an `ApiError`. When `limits`' signal aborts
 * first, the invocation is cancelled on the server, unless a last look finds it has ended, and
 * the error is `aborted`.
 */
export async function follow(api: Api, started: Invocation, limits: Limits = {}): Promise<unknown> {
  let now = started
  let wait = FIRST_WAIT
  try {
    while (!ENDS.includes(now.status)) {
      await pause(Math.round(wait), limits.signal)
      now = await invocation(api, started.id, limits)
      wait = Math.min(wait * GROWTH, LONGEST_WAIT)
    }
  } catch (e) {
    if (limits.signal?.aborted !== true) throw e
    // A quick action has ended in the time of a wait: asked to cancel it, the server would refuse,
    // and the browser show the refusal in its console (P4.08a″).
    const last = await invocation(api, started.id).catch(() => undefined)
    if (last === undefined || !ENDS.includes(last.status)) {
      await cancel(api, started.id).catch(() => undefined)
    }
    throw unanswered('aborted', e)
  }
  if (now.status === 'completed') return now.output
  throw ended(now)
}

/** Runs the action at `path` with `input` to its end: its output, or an `ApiError`. */
export async function act<P extends ActionPath>(
  api: Api,
  path: P,
  input: Input<P>,
  limits?: Limits,
): Promise<Output<P>> {
  return (await follow(api, await start(api, path, input, limits), limits)) as Output<P>
}
