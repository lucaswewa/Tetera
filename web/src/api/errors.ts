/**
 * One error for every way a call fails (P4.03a, ADR-0039): no answer, the time limit, the
 * caller's abort, or an answer that isn't a success, in each of the server's shapes:
 *
 * - `{"detail": "…"}`, for what isn't there, or can't be done now;
 * - a 422's list, `{"detail": [{"loc": ["body", "green"], "msg": "…", "type": "…"}]}`, from
 *   the server's checks and from a device that refuses a value;
 * - problem details, `{"type", "title", "status", "detail", "instance"}`, from a property's
 *   fault and an action's failure;
 * - plain text, from the routes beside the Things';
 * - `{"kind": "…", "error": "…"}`, from an upload's refusal (P4.08c).
 *
 * An action that ends in `error`, or is cancelled by someone else, is one too.
 */

/** What went wrong. */
export type ApiErrorKind =
  /** No answer: the server couldn't be reached, or the connection broke. */
  | 'network'
  /** No answer within the call's time limit. */
  | 'timeout'
  /** The caller gave up. */
  | 'aborted'
  /** An answer of 4xx, but 422: not there, not allowed, or not now. */
  | 'refused'
  /** A 422: the value or the input refused, with the fields named. */
  | 'invalid'
  /** An answer of 5xx: the server's fault. */
  | 'server'
  /** An action that ended in `error`. */
  | 'failed'
  /** An action cancelled, not by its caller. */
  | 'cancelled'

/** A field a 422 refused: where in the body, empty for the whole value; why; and the check. */
export interface RefusedField {
  path: (string | number)[]
  message: string
  type: string
}

/** The instrument's kinds of error, which lead the message of an action's failure. */
export const REASONS = ['invalid_argument', 'not_found', 'busy', 'hardware', 'timeout', 'internal']

/** What an `ApiError` holds beyond its kind and message. */
export interface ApiErrorParts {
  status?: number | undefined
  reason?: string | undefined
  fields?: RefusedField[]
  body?: unknown
  cause?: unknown
}

/** A call that failed, however it failed. */
export class ApiError extends Error {
  /** What went wrong. */
  readonly kind: ApiErrorKind
  /** The answer's status, or the failed action's problem's. */
  readonly status: number | undefined
  /** The instrument's kind of error, one of `REASONS`, when the message leads with it. */
  readonly reason: string | undefined
  /** The fields a 422 refused. */
  readonly fields: readonly RefusedField[]
  /** The answer's body as the server gave it, JSON read, or the ended invocation. */
  readonly body: unknown

  constructor(kind: ApiErrorKind, message: string, parts: ApiErrorParts = {}) {
    super(message, parts.cause === undefined ? undefined : { cause: parts.cause })
    this.name = 'ApiError'
    this.kind = kind
    this.status = parts.status
    this.reason = parts.reason
    this.fields = parts.fields ?? []
    this.body = parts.body
  }
}

type Record_ = Record<string, unknown>

function isRecord(value: unknown): value is Record_ {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/** The fields of a 422's list, `body` its first part of each place left out. */
function refused(body: unknown): RefusedField[] {
  if (!isRecord(body) || !Array.isArray(body.detail)) return []
  return body.detail.filter(isRecord).map((item) => {
    const place = Array.isArray(item.loc) ? item.loc : []
    const path = place.filter((p): p is string | number => ['string', 'number'].includes(typeof p))
    return {
      path: path[0] === 'body' ? path.slice(1) : path,
      // A device's refusal comes as the checks' "Value error, …": its own words are enough.
      message: typeof item.msg === 'string' ? item.msg.replace(/^Value error, /, '') : '',
      type: typeof item.type === 'string' ? item.type : '',
    }
  })
}

/** The server's message in `body`, whatever its shape; empty if it gave none. */
function said(body: unknown, fields: RefusedField[]): string {
  if (typeof body === 'string') return body.trim()
  if (fields.length > 0) {
    return fields
      .map((f) => (f.path.length > 0 ? `${f.path.join('.')}: ` : '') + f.message)
      .join('; ')
  }
  if (!isRecord(body)) return ''
  for (const key of ['detail', 'title', 'error']) {
    const text = body[key]
    if (typeof text === 'string' && text !== '') return text
  }
  return ''
}

/** The instrument's kind of error leading `message`, as in "busy: …". */
function reasonOf(message: string): string | undefined {
  const lead = /^([a-z_]+): /.exec(message)?.[1]
  return lead !== undefined && REASONS.includes(lead) ? lead : undefined
}

/** The error for an answer of `status` that isn't a success, its `body` JSON read, or text. */
export function answered(status: number, body: unknown): ApiError {
  const kind = status === 422 ? 'invalid' : status < 500 ? 'refused' : 'server'
  const fields = refused(body)
  const message = said(body, fields) || `the server answered ${status}`
  return new ApiError(kind, message, { status, reason: reasonOf(message), fields, body })
}

const UNANSWERED = {
  network: "the server couldn't be reached",
  timeout: 'the server gave no answer in time',
  aborted: 'the call was given up',
} as const

/** The error for a call that had no answer, `why` from its signals, `cause` what was thrown. */
export function unanswered(why: keyof typeof UNANSWERED, cause: unknown): ApiError {
  return new ApiError(why, UNANSWERED[why], { cause })
}

/** An invocation as far as its end needs: its status, and its problem if it failed. */
export interface Ended {
  status: string
  error?: { detail?: string | null; title?: string | null; status?: number | null } | null
}

/** The error for an invocation that ended other than `completed`. */
export function ended(invocation: Ended): ApiError {
  if (invocation.status === 'cancelled') {
    return new ApiError('cancelled', 'the action was cancelled', { body: invocation })
  }
  const problem = invocation.error ?? {}
  const message = problem.detail || problem.title || 'the action failed'
  const status = problem.status ?? undefined
  return new ApiError('failed', message, { status, reason: reasonOf(message), body: invocation })
}
