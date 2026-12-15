/**
 * The connection's state (P4.03b, ADR-0039, Q79): from the `status` Thing's socket, which brings
 * its status each second. Online while it does; Lost after 3 s without a message, or when the
 * socket closes, and Online again at the next; Waiting before the first. Each time the socket
 * opens, the server's API version is read from its document: Mismatch when it isn't the one
 * the app's types were made from.
 *
 * A restart the app asked for (P4.11d) is expected: once the server goes away, the connection is
 * Restarting as well as Lost, until it is heard again. Its state stays as it was, so whatever
 * reads Lost reads it still; only what the shell says changes. An expectation lapses
 * `RESTART_WITHIN` after it is made: a server not back by then is Lost alone.
 */
import { inject, readonly, shallowRef, type InjectionKey, type Ref } from 'vue'
import type { Api } from './client'
import type { Sockets } from './sockets'
import { API_VERSION } from './version'

/** How long the connection may go without a message before it is Lost, ms. */
export const SILENCE = 3_000

/** How long a restart the app asked for is expected, ms: the server away and back within it. */
export const RESTART_WITHIN = 120_000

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
  readonly #restarting = shallowRef(false)
  /** Where it stands. */
  readonly state: Readonly<Ref<ConnectionState>> = readonly(this.#state)
  /** The server's API version, once read. */
  readonly version: Readonly<Ref<string | undefined>> = readonly(this.#version)
  /** Whether the server is away for a restart the app asked for. */
  readonly restarting: Readonly<Ref<boolean>> = readonly(this.#restarting)
  #heard = false
  #lost = false
  /** Whether a restart is expected, until the server is heard again after going away. */
  #expecting = false
  #lapse: ReturnType<typeof setTimeout> | undefined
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
    clearTimeout(this.#lapse)
    this.#reading?.abort()
  }

  /** Expects the server to go away and come back, as a restart the app asked for does: it is
   * Restarting while it is away, for no longer than `RESTART_WITHIN`. */
  expectRestart(): void {
    this.#expecting = true
    this.#restarting.value = this.#lost
    clearTimeout(this.#lapse)
    this.#lapse = setTimeout(() => this.#expected(), RESTART_WITHIN)
  }

  /** Forgets the restart expected: its confirmation was refused, so it won't come. */
  forgetRestart(): void {
    clearTimeout(this.#lapse)
    this.#expected()
  }

  /** No restart is expected now: one that has come back, or lapsed. A lapse still to come
   * then changes nothing. */
  #expected(): void {
    this.#expecting = false
    this.#restarting.value = false
  }

  /** Waits for the next message, for no longer than `SILENCE`. */
  #listen(): void {
    clearTimeout(this.#silence)
    this.#silence = setTimeout(() => this.#lose(), SILENCE)
  }

  #heardFrom(): void {
    if (this.#restarting.value) this.#expected()
    this.#heard = true
    this.#lost = false
    this.#listen()
    this.#show()
  }

  #lose(): void {
    clearTimeout(this.#silence)
    this.#lost = true
    if (this.#expecting) this.#restarting.value = true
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
