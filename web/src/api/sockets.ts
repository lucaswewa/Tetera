/**
 * The Things' sockets (P4.03b, ADR-0039): one WebSocket for each Thing in use, `/{thing}/ws`,
 * shared by all who follow it. It opens with its first listener and closes after its last; it
 * asks again for all that its listeners follow each time it opens, as the server forgets; and
 * closed by the server, it opens again after a wait, growing while it fails.
 *
 * The server has no unsubscribe: a listener that leaves is no longer told, and what only it
 * followed is asked for no more once the socket opens again.
 */

import { inject, type InjectionKey } from 'vue'

/** The first wait before a closed socket opens again, ms. */
export const FIRST_WAIT = 250

/** The longest wait, ms: each is twice the last, up to it. */
export const LONGEST_WAIT = 10_000

/** How long a socket must stay open for the wait after it closes to be the first again, ms. */
export const STEADY = 5_000

/** What the sockets need of the browser's WebSocket: a test gives a fake. */
export interface SocketLike {
  onopen: ((event: Event) => void) | null
  onmessage: ((message: MessageEvent) => void) | null
  onclose: ((event: CloseEvent) => void) | null
  onerror: ((event: Event) => void) | null
  send(text: string): void
  close(code?: number, reason?: string): void
}

/** Opens a socket at `url`. */
export type Opener = (url: string) => SocketLike

/** What a listener follows of a Thing: its properties' values and its events, by name. */
export interface Followed {
  readonly properties?: readonly string[]
  readonly events?: readonly string[]
}

/** What a listener is told of its Thing. Each part is optional. */
export interface Listener {
  /** The socket is open and has asked for what the listener follows. The server sends no
   * first value, so what the listener keeps is to be read again now. */
  opened?(): void
  /** A property's value, as the server sent it. */
  property?(name: string, value: unknown): void
  /** An event's data, and its time, as the server wrote it. */
  event?(name: string, data: unknown, time: string): void
  /** The socket closed: nothing is told until it opens again. */
  closed?(): void
  /** The server won't follow `name`: it isn't there, or can't be observed. */
  refused?(name: string, why: string): void
}

/** The address of Thing `thing`'s socket, at `base`, the server's `http(s)://` origin. */
export function socketUrl(base: string, thing: string): string {
  const url = new URL(`/${encodeURIComponent(thing)}/ws`, base)
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:'
  return url.href
}

/** The browser's own WebSocket. */
const browserSocket: Opener = (url) => new WebSocket(url)

type Kind = 'properties' | 'events'

/** The message that asks for each kind. */
const ASK: Record<Kind, string> = {
  properties: 'addPropertyObservation',
  events: 'addEventSubscription',
}

/** What the server says it refused, by the operation it names. */
const REFUSED_KIND: Record<string, Kind> = {
  observeproperty: 'properties',
  subscribeevent: 'events',
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** One Thing's socket, and its listeners. */
class ThingSocket {
  readonly #url: string
  readonly #open: Opener
  readonly #emptied: () => void
  readonly #listeners = new Map<symbol, { followed: Followed; listener: Listener }>()
  #socket: SocketLike | undefined
  #isOpen = false
  /** What this socket has asked for since it opened. */
  #asked: Record<Kind, Set<string>> = { properties: new Set(), events: new Set() }
  #wait = FIRST_WAIT
  #openedAt = 0
  #timer: ReturnType<typeof setTimeout> | undefined

  constructor(url: string, open: Opener, emptied: () => void) {
    this.#url = url
    this.#open = open
    this.#emptied = emptied
  }

  get isOpen(): boolean {
    return this.#isOpen
  }

  /** Adds a listener: asks at once for what it follows if the socket is open, else opens it. */
  join(followed: Followed, listener: Listener): () => void {
    const key = Symbol('listener')
    this.#listeners.set(key, { followed, listener })
    if (this.#isOpen) {
      this.#ask(followed)
      listener.opened?.()
    } else if (this.#socket === undefined && this.#timer === undefined) {
      this.#connect()
    }
    return () => this.#leave(key)
  }

  #leave(key: symbol): void {
    if (!this.#listeners.delete(key) || this.#listeners.size > 0) return
    clearTimeout(this.#timer)
    this.#timer = undefined
    const socket = this.#socket
    this.#forget()
    socket?.close(1000, 'no one follows the Thing')
    this.#emptied()
  }

  /** Drops the socket, its handlers first, so that nothing it does later is heard. */
  #forget(): void {
    if (this.#socket !== undefined) {
      this.#socket.onopen = this.#socket.onmessage = this.#socket.onclose = null
      this.#socket.onerror = null
    }
    this.#socket = undefined
    this.#isOpen = false
    this.#asked = { properties: new Set(), events: new Set() }
  }

  #connect(): void {
    this.#timer = undefined
    const socket = this.#open(this.#url)
    this.#socket = socket
    socket.onopen = () => {
      this.#isOpen = true
      this.#openedAt = Date.now()
      for (const { followed } of this.#listeners.values()) this.#ask(followed)
      for (const { listener } of [...this.#listeners.values()]) listener.opened?.()
    }
    socket.onmessage = (message) => this.#read(message.data)
    // A failed socket closes too: its close is what's answered.
    socket.onerror = () => undefined
    socket.onclose = () => this.#closed()
  }

  /** Asks for each name not yet asked for, each in a message of its own: the server skips the
   * rest of a message after a name it refuses. */
  #ask(followed: Followed): void {
    for (const kind of ['properties', 'events'] as const) {
      for (const name of followed[kind] ?? []) {
        if (this.#asked[kind].has(name)) continue
        this.#asked[kind].add(name)
        this.#socket?.send(JSON.stringify({ messageType: ASK[kind], data: { [name]: true } }))
      }
    }
  }

  #closed(): void {
    const wasOpen = this.#isOpen
    const steady = wasOpen && Date.now() - this.#openedAt >= STEADY
    this.#forget()
    if (steady) this.#wait = FIRST_WAIT
    this.#timer = setTimeout(() => this.#connect(), this.#wait)
    this.#wait = Math.min(this.#wait * 2, LONGEST_WAIT)
    if (wasOpen) for (const { listener } of [...this.#listeners.values()]) listener.closed?.()
  }

  /** Tells each listener what it follows of a message; reads nothing else. */
  #read(data: unknown): void {
    let told: unknown
    try {
      told = JSON.parse(String(data))
    } catch {
      return
    }
    if (!isRecord(told)) return
    const each = (kind: Kind, name: string, tell: (listener: Listener) => void) => {
      for (const { followed, listener } of [...this.#listeners.values()]) {
        if (followed[kind]?.includes(name) === true) tell(listener)
      }
    }
    const { messageType, data: body } = told
    if (messageType === 'propertyStatus' && isRecord(body)) {
      for (const [name, value] of Object.entries(body)) {
        each('properties', name, (listener) => listener.property?.(name, value))
      }
    } else if (messageType === 'event' && isRecord(body)) {
      for (const [name, value] of Object.entries(body)) {
        if (!isRecord(value)) continue
        const time = typeof value.timestamp === 'string' ? value.timestamp : ''
        each('events', name, (listener) => listener.event?.(name, value.data, time))
      }
    } else if (messageType === 'response' && typeof told.name === 'string') {
      const kind = REFUSED_KIND[String(told.operation)]
      if (kind === undefined) return
      const { name } = told
      const error = isRecord(told.error) ? told.error : {}
      const why = error.detail ?? error.title ?? 'refused'
      each(kind, name, (listener) => listener.refused?.(name, String(why)))
    }
  }
}

/** The Things' sockets at `base`, the server's origin, each opened by `open`. */
export class Sockets {
  readonly #base: string
  readonly #open: Opener
  readonly #things = new Map<string, ThingSocket>()

  constructor(base: string, open: Opener = browserSocket) {
    this.#base = base
    this.#open = open
  }

  /** Follows `followed` of Thing `thing`, telling `listener`; the answer leaves. */
  follow(thing: string, followed: Followed, listener: Listener): () => void {
    let socket = this.#things.get(thing)
    if (socket === undefined) {
      socket = new ThingSocket(socketUrl(this.#base, thing), this.#open, () =>
        this.#things.delete(thing),
      )
      this.#things.set(thing, socket)
    }
    return socket.join(followed, listener)
  }

  /** Whether Thing `thing`'s socket is open. */
  isOpen(thing: string): boolean {
    return this.#things.get(thing)?.isOpen === true
  }
}

export const SOCKETS: InjectionKey<Sockets> = Symbol('sockets')

/** The app's sockets: `app/` provides them as `SOCKETS`. */
export function useSockets(): Sockets {
  const sockets = inject(SOCKETS, undefined)
  if (sockets === undefined)
    throw new Error('no sockets were provided: `app/` provides them as `SOCKETS`')
  return sockets
}
