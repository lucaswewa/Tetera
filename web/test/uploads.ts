// An XMLHttpRequest by hand, for an upload (P4.08c′): what it was asked to send, and its progress,
// its answer, its failure and its abort, told when a test says.
import { vi } from 'vitest'

/** One upload, as the page's `XMLHttpRequest` would make it. */
export class FakeRequest {
  method = ''
  url = ''
  headers: Record<string, string> = {}
  body: unknown = undefined
  status = 0
  responseText = ''
  aborted = false
  readonly upload = new EventTarget()
  readonly #events = new EventTarget()

  constructor() {
    made.push(this)
  }

  addEventListener(type: string, listener: EventListener): void {
    this.#events.addEventListener(type, listener)
  }

  open(method: string, url: string): void {
    this.method = method
    this.url = url
  }

  setRequestHeader(name: string, value: string): void {
    this.headers[name.toLowerCase()] = value
  }

  send(body: unknown): void {
    this.body = body
  }

  abort(): void {
    this.aborted = true
    this.#events.dispatchEvent(new Event('abort'))
  }

  /** `loaded` bytes gone of `total`, its length known unless told. */
  progress(loaded: number, total: number, known = true): void {
    const event = new ProgressEvent('progress', { loaded, total, lengthComputable: known })
    this.upload.dispatchEvent(event)
  }

  /** The server's answer: `status`, and `body` as JSON or text. */
  answer(status: number, body: unknown): void {
    this.status = status
    this.responseText = typeof body === 'string' ? body : JSON.stringify(body)
    this.#events.dispatchEvent(new Event('load'))
  }

  /** No answer: the connection broke. */
  fail(): void {
    this.#events.dispatchEvent(new Event('error'))
  }
}

const made: FakeRequest[] = []

/** The page's `XMLHttpRequest` made by hand: each upload made, the latest last. */
export function fakeUploads() {
  made.length = 0
  vi.stubGlobal('XMLHttpRequest', FakeRequest)
  return {
    made,
    /** The latest upload made. */
    last: (): FakeRequest => {
      const one = made.at(-1)
      if (one === undefined) throw new Error('no upload was made')
      return one
    },
  }
}
