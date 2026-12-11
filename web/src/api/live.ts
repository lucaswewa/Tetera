/**
 * The Things' state in the app as the server has it (P4.03b′, ADR-0039): for each Thing in use,
 * made from its description, its properties kept up and its events told.
 *
 * - **A property the socket tells** is kept by it, and read again each time the socket opens, as
 *   the server sends no first value (OScope's W2.2 lost a write made 18 ms after its socket
 *   opened); and 250 ms after a burst of its values ends, as the server drops a value, and keeps
 *   the socket, when five wait to be sent (teta-wot's broker), and the last may be the one
 *   dropped.
 * - **Any other** is read at the quickest interval any of its followers asked for, 1 s unless
 *   told, and again after each of its Thing's events, as an event may be its change: at most
 *   once every 250 ms, with a last read after a burst (OScope's W4.1).
 * - **A write shows at once,** and goes back, with the server's reason, if it is refused.
 * - **A value is stale** once the server hasn't confirmed it for 5 s: an open socket confirms
 *   what it keeps, and a read what it reads.
 * - **While the connection is Lost,** nothing is read, as each read would fail; once it is back,
 *   everything polled is read at once, and what the sockets keep is read as they open.
 *
 * In `api/`, beside the client and the sockets, as every feature reads the Things, and one feature
 * never imports another (ADR-0035).
 */
import { defineStore } from 'pinia'
import { computed, onScopeDispose, reactive, shallowRef, watch, type ComputedRef } from 'vue'
import { useApi, type Api } from './client'
import { useConnection } from './connection'
import { useSockets, type Sockets } from './sockets'
import { descriptions, formFor, readAt, writeAt, type ThingDescription } from './things'

/** How often a property its socket doesn't tell is read, unless asked otherwise, ms. */
export const EVERY = 1_000

/** The least time between the reads an event brings, ms. */
export const AFTER_EVENT = 250

/** How long after the last of a burst of a property's values it is read, ms: values told less
 * than this apart are a burst. */
export const SETTLE = 250

/** How long a value may go unconfirmed by the server before it is stale, ms. */
export const STALE = 5_000

/** A property as the app has it. */
export interface PropertyState {
  /** Its value: read, told, or written; undefined until then. */
  value: unknown
  /** Whether it has a value yet. */
  known: boolean
  /** Whether the server hasn't confirmed it for 5 s. */
  stale: boolean
  /** Why it couldn't be read, the last time it was. */
  unread: string | undefined
  /** Why the server refused the last write, if it did. */
  refusal: string | undefined
  /** Whether a write is on its way. */
  writing: boolean
}

/** An event, as its Thing told it. */
export interface ThingEvent {
  data: unknown
  time: string
}

/** What failed, in the server's words, or the thrown error's. */
const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

const fresh = (): PropertyState => ({
  value: undefined,
  known: false,
  stale: false,
  unread: undefined,
  refusal: undefined,
  writing: false,
})

/** A Thing in use, kept up from the server through `api` and `sockets`. */
export class LiveThing {
  readonly name: string
  readonly description: ThingDescription
  /** Each property, by name: its state, kept up while it is followed. */
  readonly properties: Record<string, PropertyState>
  readonly #api: Api
  readonly #sockets: Sockets
  /** The interval each follower of a property asked for, by property. */
  readonly #followers = new Map<string, number[]>()
  /** How to leave the socket of each property it keeps. */
  readonly #observing = new Map<string, () => void>()
  readonly #listeners = new Map<string, Set<(event: ThingEvent) => void>>()
  #leaveEvents: (() => void) | undefined
  #timer: ReturnType<typeof setInterval> | undefined
  #every: number | undefined
  #afterEvent: ReturnType<typeof setTimeout> | undefined
  #lastEventRead = Number.NEGATIVE_INFINITY
  /** Whether the server is lost: nothing is read until it is back. */
  #lost = false
  /** The reads on their way, by property, and whether another is wanted after each. */
  readonly #reading = new Map<string, boolean>()
  /** How many values were told or written, by property: a read begun before one is older. */
  readonly #changes = new Map<string, number>()
  /** How many writes are on their way, by property. */
  readonly #writes = new Map<string, number>()
  readonly #staleTimers = new Map<string, ReturnType<typeof setTimeout>>()
  /** When the socket last told each property's value, and the read after its burst. */
  readonly #lastTold = new Map<string, number>()
  readonly #settling = new Map<string, ReturnType<typeof setTimeout>>()

  constructor(api: Api, sockets: Sockets, name: string, description: ThingDescription) {
    this.#api = api
    this.#sockets = sockets
    this.name = name
    this.description = description
    this.properties = reactive(
      Object.fromEntries(Object.keys(description.properties ?? {}).map((key) => [key, fresh()])),
    )
  }

  /** Whether `property` can be read: it has a form to read it, and isn't only written. */
  readable(property: string): boolean {
    const affordance = this.description.properties?.[property]
    return (
      affordance !== undefined &&
      affordance.writeOnly !== true &&
      formFor(affordance, 'readproperty') !== undefined
    )
  }

  /** Whether `property`'s socket tells its changes. */
  observed(property: string): boolean {
    return this.description.properties?.[property]?.observable === true
  }

  /** Keeps `property` up, read every `every` ms if its socket doesn't tell it; the answer leaves. */
  follow(property: string, every: number = EVERY): () => void {
    if (!this.readable(property)) throw new Error(`${this.name} has no ${property} to read`)
    const intervals = this.#followers.get(property) ?? []
    intervals.push(every)
    this.#followers.set(property, intervals)
    if (this.observed(property)) {
      if (!this.#observing.has(property)) {
        this.#observing.set(
          property,
          this.#sockets.follow(
            this.name,
            { properties: [property] },
            {
              opened: () => void this.read(property),
              property: (_, value) => this.#tell(property, value),
              closed: () => this.#unconfirmed(property),
            },
          ),
        )
        // An open socket asked for it and has read it; one not yet open reads it when it opens.
        if (!this.#sockets.isOpen(this.name) && !this.#lost) void this.read(property)
      }
    } else {
      if (!this.#lost) void this.read(property)
      this.#schedule()
      this.#followEvents()
    }
    let left = false
    return () => {
      if (left) return
      left = true
      intervals.splice(intervals.indexOf(every), 1)
      if (intervals.length > 0) {
        this.#schedule()
        return
      }
      this.#followers.delete(property)
      this.#observing.get(property)?.()
      this.#observing.delete(property)
      // Nothing confirms it from now: stale 5 s after the server last did.
      if (!this.#staleTimers.has(property)) this.#unconfirmed(property)
      clearTimeout(this.#settling.get(property))
      this.#settling.delete(property)
      this.#lastTold.delete(property)
      this.#schedule()
      this.#followEvents()
    }
  }

  /** Whether the server is `lost`: while it is, nothing is polled; once it is back, what is
   * polled is read at once. */
  lose(lost: boolean): void {
    if (lost === this.#lost) return
    this.#lost = lost
    this.#schedule()
    if (!lost) for (const property of this.#polled()) void this.read(property)
  }

  /** Tells `listener` each of the Thing's `event`s; the answer leaves. */
  onEvent(event: string, listener: (event: ThingEvent) => void): () => void {
    const listeners = this.#listeners.get(event) ?? new Set()
    listeners.add(listener)
    this.#listeners.set(event, listeners)
    this.#followEvents()
    return () => {
      listeners.delete(listener)
      if (listeners.size === 0) this.#listeners.delete(event)
      this.#followEvents()
    }
  }

  /** Reads `property` now, or every property followed. A read already on its way is followed by
   * another, as the value may have changed since it began. */
  async read(property?: string): Promise<void> {
    if (property === undefined) {
      await Promise.all([...this.#followers.keys()].map((name) => this.read(name)))
      return
    }
    if (this.#reading.has(property)) {
      this.#reading.set(property, true)
      return
    }
    try {
      do {
        this.#reading.set(property, false)
        await this.#readOnce(property)
      } while (this.#reading.get(property) === true)
    } finally {
      this.#reading.delete(property)
    }
  }

  /** Writes `value` to `property`: shown at once, and back as it was, with the server's reason,
   * if refused. Whether it was taken. */
  async write(property: string, value: unknown): Promise<boolean> {
    const state = this.properties[property]
    const affordance = this.description.properties?.[property]
    const path = affordance && formFor(affordance, 'writeproperty')
    if (state === undefined || path === undefined) {
      throw new Error(`${this.name} has no ${property} to write`)
    }
    const before = { value: state.value, known: state.known }
    const mark = this.#changed(property)
    this.#writes.set(property, (this.#writes.get(property) ?? 0) + 1)
    Object.assign(state, { value, known: true, refusal: undefined, writing: true })
    let taken = false
    try {
      await writeAt(this.#api, path, value)
      taken = true
    } catch (e) {
      // Back as it was, unless another value was told, or written, since.
      if (this.#changes.get(property) === mark) Object.assign(state, before)
      state.refusal = why(e)
    } finally {
      const writes = (this.#writes.get(property) ?? 1) - 1
      this.#writes.set(property, writes)
      state.writing = writes > 0
      // A read begun during the write may have read the value before it.
      this.#changed(property)
    }
    // Taken: what the device made of it is read, unless the socket tells it.
    if (taken && !this.observed(property) && this.#followers.has(property)) void this.read(property)
    return taken
  }

  /** Counts a change of `property`'s value: the count. */
  #changed(property: string): number {
    const count = (this.#changes.get(property) ?? 0) + 1
    this.#changes.set(property, count)
    return count
  }

  async #readOnce(property: string): Promise<void> {
    const state = this.properties[property]
    const affordance = this.description.properties?.[property]
    const path = affordance && formFor(affordance, 'readproperty')
    if (state === undefined || path === undefined) return
    const mark = this.#changes.get(property) ?? 0
    try {
      const value = await readAt(this.#api, path)
      state.unread = undefined
      // A value told, or written, since the read began is newer than the read's.
      if ((this.#changes.get(property) ?? 0) === mark && !state.writing) {
        state.value = value
        state.known = true
      }
      this.#confirm(property)
    } catch (e) {
      state.unread = why(e)
    }
  }

  /** A value the socket told. */
  #tell(property: string, value: unknown): void {
    const state = this.properties[property]
    if (state === undefined) return
    this.#changed(property)
    Object.assign(state, { value, known: true, unread: undefined })
    this.#confirm(property)
    const now = Date.now()
    const last = this.#lastTold.get(property)
    this.#lastTold.set(property, now)
    if (last === undefined || now - last >= SETTLE) return
    // A burst: read once it ends, in case the server dropped its last value.
    clearTimeout(this.#settling.get(property))
    this.#settling.set(
      property,
      setTimeout(() => {
        this.#settling.delete(property)
        void this.read(property)
      }, SETTLE),
    )
  }

  /** The server confirmed `property`: stale in 5 s, unless its socket is open to keep it. */
  #confirm(property: string): void {
    const state = this.properties[property]
    if (state === undefined) return
    state.stale = false
    clearTimeout(this.#staleTimers.get(property))
    this.#staleTimers.delete(property)
    if (this.observed(property) && this.#sockets.isOpen(this.name)) return
    this.#unconfirmed(property)
  }

  /** Nothing confirms `property` from now: stale in 5 s. */
  #unconfirmed(property: string): void {
    clearTimeout(this.#staleTimers.get(property))
    this.#staleTimers.set(
      property,
      setTimeout(() => {
        const state = this.properties[property]
        if (state !== undefined) state.stale = true
      }, STALE),
    )
  }

  /** The properties followed that the socket doesn't tell. */
  #polled(): string[] {
    return [...this.#followers.keys()].filter((property) => !this.observed(property))
  }

  /** Reads what is polled at the quickest interval asked; nothing if nothing is, or while the
   * server is lost. */
  #schedule(): void {
    const intervals = this.#polled().flatMap((property) => this.#followers.get(property) ?? [])
    const every = intervals.length > 0 && !this.#lost ? Math.min(...intervals) : undefined
    if (every === this.#every) return
    clearInterval(this.#timer)
    this.#timer = undefined
    this.#every = every
    if (every !== undefined) {
      this.#timer = setInterval(() => {
        for (const property of this.#polled()) void this.read(property)
      }, every)
    }
  }

  /** Follows the Thing's events while anything needs them: a listener, or a property polled. */
  #followEvents(): void {
    const events = Object.keys(this.description.events ?? {})
    const needed = events.length > 0 && (this.#listeners.size > 0 || this.#polled().length > 0)
    if (needed && this.#leaveEvents === undefined) {
      this.#leaveEvents = this.#sockets.follow(
        this.name,
        { events },
        { event: (event, data, time) => this.#event(event, data, time) },
      )
    } else if (!needed && this.#leaveEvents !== undefined) {
      this.#leaveEvents()
      this.#leaveEvents = undefined
      clearTimeout(this.#afterEvent)
      this.#afterEvent = undefined
    }
  }

  #event(event: string, data: unknown, time: string): void {
    for (const listener of [...(this.#listeners.get(event) ?? [])]) listener({ data, time })
    this.#readAfterEvent()
  }

  /** What is polled, read again after an event: at once if the last such read was 250 ms ago,
   * else once that much has passed, one read for a burst. */
  #readAfterEvent(): void {
    if (this.#afterEvent !== undefined) return
    const readPolled = () => {
      this.#lastEventRead = Date.now()
      for (const property of this.#polled()) void this.read(property)
    }
    const since = Date.now() - this.#lastEventRead
    if (since >= AFTER_EVENT) {
      readPolled()
      return
    }
    this.#afterEvent = setTimeout(() => {
      this.#afterEvent = undefined
      readPolled()
    }, AFTER_EVENT - since)
  }
}

/** The Things: their descriptions, read once, and each one in use, kept up, and paused while the
 * connection is Lost. */
export const useThings = defineStore('things', () => {
  const api = useApi()
  const sockets = useSockets()
  const connection = useConnection()
  const lost = () => connection.state.value === 'lost'
  const described = shallowRef<Record<string, ThingDescription> | undefined>(undefined)
  const unread = shallowRef<string | undefined>(undefined)
  let loading: Promise<Record<string, ThingDescription>> | undefined
  const live = new Map<string, LiveThing>()

  /** The Things' descriptions, read once, and again after a failure. */
  function load(): Promise<Record<string, ThingDescription>> {
    loading ??= descriptions(api).then(
      (read) => {
        described.value = read
        unread.value = undefined
        return read
      },
      (e: unknown) => {
        loading = undefined
        unread.value = why(e)
        throw e
      },
    )
    return loading
  }

  /** Thing `name`, kept up while followed; none until the descriptions are read, nor for a
   * name they lack. */
  function thing(name: string): LiveThing | undefined {
    const description = described.value?.[name]
    if (description === undefined) return undefined
    let found = live.get(name)
    if (found === undefined) {
      found = new LiveThing(api, sockets, name, description)
      found.lose(lost())
      live.set(name, found)
    }
    return found
  }

  watch(lost, (now) => {
    for (const one of live.values()) one.lose(now)
  })

  return { described, unread, load, thing }
})

/** Property `property` of Thing `thing`, kept up while the calling component lasts: its state,
 * undefined until its description is read, and `write`. */
export function useProperty(
  thing: string,
  property: string,
  every?: number,
): { state: ComputedRef<PropertyState | undefined>; write: (value: unknown) => Promise<boolean> } {
  const things = useThings()
  let leave: (() => void) | undefined
  let gone = false
  const live = computed(() => things.thing(thing))
  void things
    .load()
    .then(() => {
      if (!gone) leave = live.value?.follow(property, every)
    })
    .catch(() => undefined)
  onScopeDispose(() => {
    gone = true
    leave?.()
  })
  return {
    state: computed(() => live.value?.properties[property]),
    write: async (value) => {
      const found = live.value
      if (found === undefined) throw new Error(`there is no Thing ${thing} to write to`)
      return found.write(property, value)
    },
  }
}

/** Thing `thing`'s `event`s while the calling component lasts, the newest `keep` of them, the
 * newest last. */
export function useEvents(thing: string, event: string, keep = 10) {
  const things = useThings()
  const told = shallowRef<ThingEvent[]>([])
  let leave: (() => void) | undefined
  let gone = false
  void things
    .load()
    .then(() => {
      if (gone) return
      leave = things.thing(thing)?.onEvent(event, (one) => {
        told.value = [...told.value, one].slice(-keep)
      })
    })
    .catch(() => undefined)
  onScopeDispose(() => {
    gone = true
    leave?.()
  })
  return told
}
