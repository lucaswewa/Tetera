// The preview's stream, as its worker runs it (P4.05a, ADR-0040): the socket to
// `/preview/stream`, the client's whole state sent with each message, each frame's header read,
// its JPEG decoded, and the bitmap handed to the page, which says when it has drawn it. Kept apart
// from the worker's own scope, `worker.ts`, so that a test gives it a socket and a decoder by hand.
import { readFrame, type FrameHeader } from './header'

/** What the page asks the server for (ADR-0019 §2); a field left out takes the Thing's default. */
export interface PreviewState {
  /** The viewport, device pixels: the largest preview the page can show. */
  readonly width: number
  readonly height: number
  readonly quality?: number
  readonly max_rate?: number
  /** Whether each preview is steadied against the microscope's vibration (P5.06c). */
  readonly steady?: boolean
  /** The region of the frame shown, its pixels: the whole frame when left out (P4.05b). */
  readonly roi?: {
    readonly x: number
    readonly y: number
    readonly width: number
    readonly height: number
  }
}

/** What the page tells the worker. */
export type ToWorker =
  | { readonly kind: 'open'; readonly url: string; readonly state: PreviewState }
  | { readonly kind: 'state'; readonly state: PreviewState }
  | { readonly kind: 'drawn'; readonly sequence: number }
  | { readonly kind: 'rest' }
  | { readonly kind: 'close' }

/** What the worker tells the page. `waited` is a frame's time in the worker, from its receipt
 * to its bitmap being handed over, ms on the worker's clock. */
export type FromWorker =
  | {
      readonly kind: 'frame'
      readonly header: FrameHeader
      readonly bitmap: ImageBitmap
      readonly waited: number
    }
  | { readonly kind: 'refused'; readonly why: string }
  | { readonly kind: 'closed' }

/** The part of a WebSocket the stream uses. */
export interface SocketLike {
  binaryType: BinaryType
  readonly readyState: number
  send(data: string): void
  close(): void
  onopen: ((event: Event) => void) | null
  onmessage: ((event: MessageEvent) => void) | null
  onclose: ((event: CloseEvent) => void) | null
}

/** What the stream needs of its worker. */
export interface StreamHost {
  open(url: string): SocketLike
  decode(jpeg: Uint8Array): Promise<ImageBitmap>
  post(message: FromWorker, transfer?: Transferable[]): void
  /** ms on the worker's clock. */
  now(): number
  /** Runs `run` after `ms`; what it returns cancels it. */
  later(run: () => void, ms: number): () => void
}

/** A socket's state once open. */
const OPEN = 1

/** The wait before opening a socket again after it closed unasked, doubling to the longest. */
export const FIRST_RETRY = 250
export const LONGEST_RETRY = 10_000

export class PreviewStream {
  readonly #host: StreamHost
  #url = ''
  #state: PreviewState = { width: 0, height: 0 }
  /** The last frame the page drew, sent with every message; null before any on this socket. */
  #ack: number | null = null
  #socket: SocketLike | undefined
  #closing = false
  #retry = FIRST_RETRY
  #cancelRetry: (() => void) | undefined

  constructor(host: StreamHost) {
    this.#host = host
  }

  /** Takes the page's message. */
  receive(message: ToWorker): void {
    switch (message.kind) {
      case 'open':
        this.#url = message.url
        this.#state = message.state
        this.#closing = false
        this.#connect()
        break
      case 'state':
        this.#state = message.state
        this.#send()
        break
      case 'drawn':
        this.#ack = message.sequence
        this.#send()
        break
      case 'rest':
        this.#disconnect()
        break
      case 'close':
        this.#closing = true
        // The page ends the worker once the socket's close has gone (ADR-0040).
        if (!this.#disconnect()) this.#host.post({ kind: 'closed' })
        break
    }
  }

  #connect() {
    this.#cancelRetry?.()
    this.#cancelRetry = undefined
    if (this.#socket !== undefined) return
    const socket = this.#host.open(this.#url)
    this.#socket = socket
    this.#ack = null
    socket.binaryType = 'arraybuffer'
    socket.onopen = () => this.#send()
    socket.onmessage = (event) => this.#take(socket, event.data)
    socket.onclose = () => {
      if (this.#socket !== socket) return
      this.#socket = undefined
      if (this.#closing) this.#host.post({ kind: 'closed' })
      else this.#again()
    }
  }

  /** Closes the socket; false if there was none. */
  #disconnect(): boolean {
    this.#cancelRetry?.()
    this.#cancelRetry = undefined
    const socket = this.#socket
    if (socket === undefined) return false
    if (!this.#closing) this.#socket = undefined
    socket.close()
    return true
  }

  /** Opens the socket again after it closed unasked: 250 ms, doubling to 10 s, and back to
   * 250 ms once a frame comes. Resting, closing and a frame it can't read take the socket away
   * before closing it, and cancel the wait, so that a close they make isn't one unasked. */
  #again() {
    const wait = this.#retry
    this.#retry = Math.min(this.#retry * 2, LONGEST_RETRY)
    this.#cancelRetry = this.#host.later(() => {
      this.#cancelRetry = undefined
      this.#connect()
    }, wait)
  }

  /** The whole state, with the last frame drawn (ADR-0019 §2). */
  #send() {
    const socket = this.#socket
    if (socket?.readyState !== OPEN) return
    socket.send(JSON.stringify({ ...this.#state, ack: this.#ack }))
  }

  #take(socket: SocketLike, data: unknown) {
    if (typeof data === 'string') {
      // The server's word on a message it refused: `{"error": …}`, which changes nothing.
      this.#host.post({ kind: 'refused', why: said(data) })
      return
    }
    if (!(data instanceof ArrayBuffer)) return
    const received = this.#host.now()
    let frame
    try {
      frame = readFrame(data)
    } catch (e) {
      // Not a frame this app can read: the stream stops until the page opens it again.
      this.#disconnect()
      this.#host.post({ kind: 'refused', why: (e as Error).message })
      return
    }
    this.#retry = FIRST_RETRY
    const { header } = frame
    this.#host.decode(frame.jpeg).then(
      (bitmap) => {
        if (this.#socket !== socket) {
          bitmap.close()
          return
        }
        const waited = this.#host.now() - received
        this.#host.post({ kind: 'frame', header, bitmap, waited }, [bitmap])
      },
      () => {
        // A JPEG that doesn't decode is passed over, acknowledged so the server goes on.
        if (this.#socket !== socket) return
        this.#ack = header.sequence
        this.#send()
      },
    )
  }
}

/** The server's refusal in its words. */
function said(text: string): string {
  try {
    const body = JSON.parse(text) as { error?: unknown }
    return typeof body.error === 'string' ? body.error : text
  } catch {
    return text
  }
}
