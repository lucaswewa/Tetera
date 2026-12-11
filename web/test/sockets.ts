// The Things' sockets by hand (P4.03b): each socket the app opens is kept, and the test plays
// the server, opening it, telling it messages and closing it.
import { Sockets, type SocketLike } from '../src/api/sockets'

/** A socket the app opened, which the test answers as the server would. */
export class FakeSocket implements SocketLike {
  onopen: SocketLike['onopen'] = null
  onmessage: SocketLike['onmessage'] = null
  onclose: SocketLike['onclose'] = null
  onerror: SocketLike['onerror'] = null
  /** What the app sent, read as JSON. */
  readonly sent: unknown[] = []
  /** How the app closed it, if it did. */
  closedBy: { code?: number | undefined; reason?: string | undefined } | undefined

  constructor(readonly url: string) {}

  send(text: string): void {
    this.sent.push(JSON.parse(text))
  }

  close(code?: number, reason?: string): void {
    this.closedBy = { code, reason }
  }

  /** The server takes it. */
  open(): void {
    this.onopen?.(new Event('open'))
  }

  /** The server tells `message`, as JSON, or as it is if a string. */
  tell(message: unknown): void {
    const data = typeof message === 'string' ? message : JSON.stringify(message)
    this.onmessage?.(new MessageEvent('message', { data }))
  }

  /** The server closes it, or it fails to open: an error, then the close. */
  drop(code = 1006): void {
    this.onerror?.(new Event('error'))
    this.onclose?.(new CloseEvent('close', { code }))
  }
}

/** Sockets at `base` whose every socket is a fake, kept in `opened` in the order opened. */
export function fakeSockets(base = 'http://tetera.test') {
  const opened: FakeSocket[] = []
  const sockets = new Sockets(base, (url) => {
    const socket = new FakeSocket(url)
    opened.push(socket)
    return socket
  })
  /** The last socket opened for `thing`. */
  const last = (thing: string): FakeSocket => {
    const found = opened.findLast((socket) => socket.url.endsWith(`/${thing}/ws`))
    if (found === undefined) throw new Error(`no socket was opened for ${thing}`)
    return found
  }
  return { sockets, opened, last }
}

/** What asks for property `name`, as the app sends it. */
export const observing = (name: string) => ({
  messageType: 'addPropertyObservation',
  data: { [name]: true },
})

/** What asks for event `name`, as the app sends it. */
export const subscribing = (name: string) => ({
  messageType: 'addEventSubscription',
  data: { [name]: true },
})

/** A property's value, as the server tells it. */
export const valueOf = (name: string, value: unknown) => ({
  messageType: 'propertyStatus',
  data: { [name]: value },
})

/** An event, as the server tells it. */
export const eventOf = (name: string, data: unknown, timestamp = '2026-12-11T09:05:07Z') => ({
  messageType: 'event',
  data: { [name]: { data, timestamp } },
})
