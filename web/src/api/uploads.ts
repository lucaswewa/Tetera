/**
 * Uploads (P4.08c′, ADR-0043): a file sent as the body of `POST /api/v1/uploads?name=…`, and
 * staged on the server under an id, for an action to use, such as `datasets.import`; or an
 * extension's package sent as the body of `POST /extensions/packages`, and installed for the next
 * start, the extensions' own route (P2.01c, P4.11b″). Sent by
 * `XMLHttpRequest`, as `fetch` can't tell how much of a body has gone. Without a time limit, as a
 * file of gigabytes takes as long as it takes: its caller's abort stops it, and the server
 * removes what had come. It fails as every call does, as an `ApiError`.
 */
import type { Api } from './client'
import { ApiError, answered, unanswered } from './errors'

/** The routes: the uploads', and the extensions' packages'. */
export const UPLOADS = '/api/v1/uploads'
export const PACKAGES = '/extensions/packages'

/** A file staged: its id, its name and its size, as the server has them. */
export interface Uploaded {
  id: string
  name: string
  bytes: number
}

/** An upload's caller: told how many bytes have gone, of how many; and its abort. */
export interface Sending {
  sent?: (bytes: number, of: number) => void
  signal?: AbortSignal | undefined
}

/** A package installed for the next start: its extension's id, its version, its SHA-256, and
 * whether it changed what was installed. */
export interface Installed {
  id: string
  version: string
  sha256: string
  changed: boolean
}

const isInstalled = (body: unknown): body is Installed => {
  const one = body as Partial<Installed> | null
  return (
    typeof one?.id === 'string' &&
    typeof one.version === 'string' &&
    typeof one.sha256 === 'string' &&
    typeof one.changed === 'boolean'
  )
}

const isUploaded = (body: unknown): body is Uploaded => {
  const one = body as Partial<Uploaded> | null
  return (
    typeof one?.id === 'string' && typeof one.name === 'string' && typeof one.bytes === 'number'
  )
}

/** `text` as JSON, or as it is. */
const read = (text: string): unknown => {
  try {
    return JSON.parse(text) as unknown
  } catch {
    return text
  }
}

/** Uploads `file` under its own name: the file staged, or an `ApiError`. */
export const upload = (api: Api, file: File, sending: Sending = {}): Promise<Uploaded> =>
  send(api, `${UPLOADS}?name=${encodeURIComponent(file.name)}`, file, sending, (status, body) =>
    status === 201 && isUploaded(body) ? body : undefined,
  )

/** Uploads `file`, an extension's package, and installs it for the next start: what it
 * installed, or an `ApiError`. */
export const install = (api: Api, file: File, sending: Sending = {}): Promise<Installed> =>
  send(api, PACKAGES, file, sending, (status, body) =>
    status === 200 && isInstalled(body) ? body : undefined,
  )

/** Sends `file` as the body of `POST` to `route`: what `taken` makes of a success's answer, or an
 * `ApiError`, one that can't be read too. */
function send<T>(
  api: Api,
  route: string,
  file: File,
  { sent, signal }: Sending,
  taken: (status: number, body: unknown) => T | undefined,
): Promise<T> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted === true) {
      reject(unanswered('aborted', signal.reason))
      return
    }
    const request = new XMLHttpRequest()
    const stop = () => request.abort()
    signal?.addEventListener('abort', stop, { once: true })
    const end = (then: () => void) => () => {
      signal?.removeEventListener('abort', stop)
      then()
    }
    request.upload.addEventListener('progress', (e) =>
      sent?.(e.loaded, e.lengthComputable ? e.total : file.size),
    )
    request.addEventListener(
      'load',
      end(() => {
        const body = read(request.responseText)
        const made = taken(request.status, body)
        if (made !== undefined) resolve(made)
        else if (request.status < 300) {
          const why = `the answer to ${route.split('?')[0]!} can't be read`
          reject(new ApiError('server', why, { status: request.status, body }))
        } else reject(answered(request.status, body))
      }),
    )
    request.addEventListener(
      'error',
      end(() => reject(unanswered('network', undefined))),
    )
    request.addEventListener(
      'abort',
      end(() => reject(unanswered('aborted', signal?.reason))),
    )
    request.open('POST', `${api.base}${route}`)
    request.setRequestHeader('Content-Type', 'application/octet-stream')
    request.send(file)
  })
}
