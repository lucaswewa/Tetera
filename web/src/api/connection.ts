/**
 * The connection's state (P4.03b, ADR-0039, Q79): from the `status` Thing's socket, which brings
 * its status each second. Online while it does; Lost after 3 s without a message, or when the
 * socket closes, and Online again at the next; Waiting before the first. Each time the socket
 * opens, the server's API version is read from its document: Mismatch when it isn't the one
 * the app's types were made from.
 */
import { inject, readonly, shallowRef, type InjectionKey, type Ref } from 'vue'
import type { Api } from './client'
import type { Sockets } from './sockets'
import { API_VERSION } from './version'

/** How long the connection may go without a message before it is Lost, ms. */
export const SILENCE = 3_000

/** The Thing, and its property, whose messages say the server is there. */
export const HEARD = { thing: 'status', property: 'status' } as const

/** Where the connection stands. */
export type ConnectionState = 'waiting' | 'online' | 'lost' | 'mismatch'

/** The server's document, as far as its version. */
interface Document {
  info?: { version?: unknown }
}

/** The connection to the server of `api` and `sockets`, its types made for API `wanted`. */
export class Connection {
  readonly #api: Api
  readonly #sockets: Sockets
  /** The API version the app's types were made from. */
  readonly wanted: string
  readonly #state = shallowRef<ConnectionState>('waiting')
  readonly #version = shallowRef<string | undefined>(undefined)
  /** Where it stands. */
  readonly state: Readonly<Ref<ConnectionState>> = readonly(this.#state)
  /** The server's API version, once read. */
  readonly version: Readonly<Ref<string | undefined>> = readonly(this.#version)
  #heard = false
  #lost = false
  #silence: ReturnType<typeof setTimeout> | undefined
  #reading: AbortController | undefined
  #leave: (() => void) | undefined

  constructor(api: Api, sockets: Sockets, wanted: string = API_VERSION) {
    this.#api = api
    this.#sockets = sockets
    this.wanted = wanted
  }

  /** Starts following the server, if not yet. */
  start(): void {
    if (this.#leave !== undefined) return
    this.#listen()
    this.#leave = this.#sockets.follow(
      HEARD.thing,
      { properties: [HEARD.property] },
      {
        opened: () => void this.#readVersion(),
        property: () => this.#heardFrom(),
        closed: () => this.#lose(),
      },
    )
  }

  /** Stops following it: the socket is left, and the state stays as it was. */
  stop(): void {
    this.#leave?.()
    this.#leave = undefined
    clearTimeout(this.#silence)
    this.#reading?.abort()
  }

  /** Waits for the next message, for no longer than `SILENCE`. */
  #listen(): void {
    clearTimeout(this.#silence)
    this.#silence = setTimeout(() => this.#lose(), SILENCE)
  }

  #heardFrom(): void {
    this.#heard = true
    this.#lost = false
    this.#listen()
    this.#show()
  }

  #lose(): void {
    clearTimeout(this.#silence)
    this.#lost = true
    this.#show()
  }

  #show(): void {
    const mismatch = this.#version.value !== undefined && this.#version.value !== this.wanted
    this.#state.value = this.#lost
      ? 'lost'
      : mismatch
        ? 'mismatch'
        : this.#heard
          ? 'online'
          : 'waiting'
  }

  /** Reads the server's version, again at each opening: it may be another server now. */
  async #readVersion(): Promise<void> {
    this.#reading?.abort()
    const reading = new AbortController()
    this.#reading = reading
    try {
      const document = await this.#api.get('/openapi.json', (r) => r.json() as Promise<Document>, {
        signal: reading.signal,
      })
      const version = document.info?.version
      this.#version.value = typeof version === 'string' ? version : undefined
    } catch {
      // Unread, it is unknown: the next opening reads it again.
      if (reading.signal.aborted) return
      this.#version.value = undefined
    }
    this.#show()
  }
}

export const CONNECTION: InjectionKey<Connection> = Symbol('connection')

/** The app's connection, started: `app/` provides it as `CONNECTION`. */
export function useConnection(): Connection {
  const connection = inject(CONNECTION, undefined)
  if (connection === undefined) {
    throw new Error('no connection was provided: `app/` provides it as `CONNECTION`')
  }
  connection.start()
  return connection
}
