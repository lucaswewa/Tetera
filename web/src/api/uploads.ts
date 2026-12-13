/**
 * Uploads (P4.08c′, ADR-0043): a file sent as the body of `POST /api/v1/uploads?name=…`, and
 * staged on the server under an id, for an action to use, such as `datasets.import`. Sent by
 * `XMLHttpRequest`, as `fetch` can't tell how much of a body has gone. Without a time limit, as a
 * file of gigabytes takes as long as it takes: its caller's abort stops it, and the server
 * removes what had come. It fails as every call does, as an `ApiError`.
 */
import type { Api } from './client'
import { ApiError, answered, unanswered } from './errors'

/** The route. */
export const UPLOADS = '/api/v1/uploads'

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
export function upload(api: Api, file: File, { sent, signal }: Sending = {}): Promise<Uploaded> {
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
        if (request.status === 201 && isUploaded(body)) resolve(body)
        else if (request.status < 300) {
          const why = `the answer to ${UPLOADS} can't be read`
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
    request.open('POST', `${api.base}${UPLOADS}?name=${encodeURIComponent(file.name)}`)
    request.setRequestHeader('Content-Type', 'application/octet-stream')
    request.send(file)
  })
}
