/**
 * The typed client (P4.03a, ADR-0039): openapi-fetch, typed by the paths generated from the
 * server's own document, wrapped so that each call has a time limit, merged with its caller's
 * abort, and fails one way, as an `ApiError`. Properties are read and written by their paths;
 * actions are `actions.ts`'; the routes the document leaves out are `media.ts`' (P4.03a′).
 */
import createClient, { type Client } from 'openapi-fetch'
import { inject, type InjectionKey } from 'vue'
import { ApiError, answered, unanswered } from './errors'
import type { paths } from './schema'

/** How long a call waits for its answer, unless told, ms. */
export const TIME_LIMIT = 10_000

/** A call's limits: its caller's abort, and its time, ms. */
export interface Limits {
  signal?: AbortSignal | undefined
  timeLimit?: number | undefined
}

/** What openapi-fetch answers with. */
export interface Answer<T> {
  data?: T
  error?: unknown
  response: Response
}

type Path = keyof paths
type Json<T> = T extends { content: { 'application/json': infer V } } ? V : never
type NoPathParameters = { parameters: { path?: never } }

/** The paths with a value to read and no parameters: each property, and each Thing's lists. */
export type ReadPath = {
  [P in Path]: paths[P]['get'] extends NoPathParameters & { responses: { 200: unknown } }
    ? undefined extends paths[P]['post']
      ? P
      : never
    : never
}[Path]

/** The value read at `P`. */
export type Value<P extends ReadPath> = Json<NonNullable<paths[P]['get']>['responses'][200]>

/** The paths with a value to write: each writable property, and each Thing's several. */
export type WritePath = {
  [P in Path]: paths[P]['put'] extends NoPathParameters ? P : never
}[Path]

/** The value written at `P`. */
export type Written<P extends WritePath> = Json<NonNullable<paths[P]['put']>['requestBody']>

/** A signal that ends at the caller's abort or at the time limit, whichever comes first. */
function limited({ signal, timeLimit = TIME_LIMIT }: Limits) {
  const controller = new AbortController()
  let late = false
  const timer = setTimeout(() => {
    late = true
    controller.abort(new DOMException(`no answer within ${timeLimit} ms`, 'TimeoutError'))
  }, timeLimit)
  const forward = () => controller.abort(signal?.reason)
  if (signal?.aborted === true) forward()
  else signal?.addEventListener('abort', forward, { once: true })
  return {
    signal: controller.signal,
    /** Why a call had no answer. */
    why: (): 'aborted' | 'timeout' | 'network' =>
      signal?.aborted === true ? 'aborted' : late ? 'timeout' : 'network',
    done: () => {
      clearTimeout(timer)
      signal?.removeEventListener('abort', forward)
    },
  }
}

/** The server's API, its calls made at `base`, by `fetch` unless told. */
export class Api {
  /** openapi-fetch's client, typed by the generated paths. */
  readonly fetcher: Client<paths>
  readonly #base: string
  readonly #fetch: (request: Request) => Promise<Response>

  /** Where its calls are made: the server's origin. */
  get base(): string {
    return this.#base
  }

  constructor(base: string, fetch?: (request: Request) => Promise<Response>) {
    this.#base = base
    // Called as a function, not a method: the page's own fetch refuses any other `this`.
    this.#fetch = fetch ?? ((request) => globalThis.fetch(request))
    this.fetcher = createClient<paths>({ baseUrl: base, fetch: this.#fetch })
  }

  /** What `request`, given the signal to stop at, answers with: its data, or an `ApiError`. */
  async call<T>(request: (signal: AbortSignal) => Promise<Answer<T>>, limits: Limits = {}) {
    const limit = limited(limits)
    try {
      const answer = await request(limit.signal)
      if (!answer.response.ok) throw answered(answer.response.status, answer.error)
      return answer.data as T
    } catch (e) {
      throw e instanceof ApiError ? e : unanswered(limit.why(), e)
    } finally {
      limit.done()
    }
  }

  /** The value at `path`: a property's, or a Thing's list. */
  read<P extends ReadPath>(path: P, limits?: Limits): Promise<Value<P>> {
    // openapi-fetch's own types can't follow a path that is itself a type's parameter.
    return this.call((signal) => this.fetcher.GET(path as never, { signal } as never), limits)
  }

  /** Writes `value` at `path`, which the server takes or refuses. */
  async write<P extends WritePath>(path: P, value: Written<P>, limits?: Limits): Promise<void> {
    const put = (signal: AbortSignal) =>
      this.fetcher.PUT(path as never, { body: value, signal } as never)
    await this.call(put, limits)
  }

  /**
   * `GET path`, a route the document leaves out (P4.03a′): `read` makes its answer a value,
   * within the call's limits. A refusal is read from its text; an answer `read` can't take is
   * a `server` error.
   */
  get<T>(path: string, read: (response: Response) => Promise<T>, limits?: Limits): Promise<T> {
    return this.call(async (signal): Promise<Answer<T>> => {
      const response = await this.#fetch(new Request(this.#base + path, { signal }))
      if (!response.ok) return { response, error: await response.text() }
      try {
        return { response, data: await read(response) }
      } catch (e) {
        if (e instanceof ApiError || signal.aborted) throw e
        const why = e instanceof Error ? e.message : String(e)
        throw new ApiError('server', `the answer to ${path} can't be read: ${why}`, {
          status: response.status,
          cause: e,
        })
      }
    }, limits)
  }
}

/** How the app's features are given the client: `app/` provides it, under this key. */
export const API: InjectionKey<Api> = Symbol('api')

/** The client `app/` provided, for a feature's component. */
export function useApi(): Api {
  const api = inject(API, undefined)
  if (api === undefined) throw new Error('no client was provided: `app/` provides it as `API`')
  return api
}
