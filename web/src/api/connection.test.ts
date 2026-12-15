// The connection's state (P4.03b) on a hand-turned clock, from a fake status socket and a fake
// server's document: Waiting, Online, Lost by silence and by a close, Online again, Mismatch; and
// a restart the app asked for, Restarting while the server is away, until it is back or lapses
// (P4.11d).
import { createApp, defineComponent, h } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { answering, type Recorded } from '../../test/fetch'
import { fakeSockets, observing, valueOf } from '../../test/sockets'
import { CONNECTION, Connection, RESTART_WITHIN, useConnection } from './connection'
import { API_VERSION } from './version'

beforeEach(() => {
  vi.useFakeTimers()
})

afterEach(() => {
  vi.useRealTimers()
})

const document = (version: unknown): Recorded => ({
  status: 200,
  type: 'application/json',
  body: { openapi: '3.1.0', info: { title: 'Tetera', version } },
})

/** A connection whose server's document gives `versions` in turn, the last again after. */
function connecting(...versions: (Recorded | 'silent')[]) {
  const given = [...versions]
  const { api, asked } = answering((request) => {
    const answer = given.length > 1 ? given.shift() : given[0]
    if (answer === 'silent' || answer === undefined) {
      return new Promise<Response>((_, reject) => {
        request.signal.addEventListener('abort', () => reject(request.signal.reason as Error))
      })
    }
    return answer
  })
  const fake = fakeSockets()
  const connection = new Connection(api, fake.sockets)
  const status = () => fake.last('status')
  /** The status Thing's socket opens, and its version is read. */
  const opens = async () => {
    status().open()
    await vi.advanceTimersByTimeAsync(0)
  }
  /** The status Thing says its status. */
  const says = () => status().tell(valueOf('status', { level: 'ok' }))
  return { connection, fake, status, opens, says, asked }
}

describe('the connection', () => {
  it("follows the status Thing's status, and is Waiting until the first message", async () => {
    const { connection, fake, opens, says, asked } = connecting(document(API_VERSION))
    expect(connection.state.value).toBe('waiting')
    connection.start()
    connection.start()
    expect(fake.opened.map((socket) => socket.url)).toEqual(['ws://tetera.test/status/ws'])
    await opens()
    expect(fake.last('status').sent).toEqual([observing('status')])
    expect(asked.map((request) => request.url)).toEqual(['http://tetera.test/openapi.json'])
    expect(connection.state.value).toBe('waiting')
    says()
    expect(connection.state.value).toBe('online')
    expect(connection.version.value).toBe(API_VERSION)
  })

  it('is Lost after 3 s without a message, and Online again at the next', async () => {
    const { connection, opens, says } = connecting(document(API_VERSION))
    connection.start()
    await opens()
    says()
    vi.advanceTimersByTime(2_999)
    says()
    vi.advanceTimersByTime(2_999)
    expect(connection.state.value).toBe('online')
    vi.advanceTimersByTime(1)
    expect(connection.state.value).toBe('lost')
    says()
    expect(connection.state.value).toBe('online')
  })

  it('is Lost as soon as the socket closes, and Online at the first message after it opens again', async () => {
    const { connection, fake, opens, says, asked } = connecting(document(API_VERSION))
    connection.start()
    await opens()
    says()
    fake.last('status').drop(1001)
    expect(connection.state.value).toBe('lost')
    // Opened again: still Lost until the server speaks, which it does once asked again.
    await vi.advanceTimersByTimeAsync(250)
    await opens()
    expect(fake.last('status').sent).toEqual([observing('status')])
    expect(connection.state.value).toBe('lost')
    says()
    expect(connection.state.value).toBe('online')
    expect(asked).toHaveLength(2)
  })

  it('is Restarting while the server is away for a restart the app asked for, until it is back', async () => {
    const { connection, fake, opens, says } = connecting(document(API_VERSION))
    connection.start()
    await opens()
    says()
    connection.expectRestart()
    // Not yet gone: Online, and its messages don't end the expectation.
    expect(connection.restarting.value).toBe(false)
    await vi.advanceTimersByTimeAsync(1_000)
    says()
    expect(connection.state.value).toBe('online')
    fake.last('status').drop(1001)
    expect(connection.state.value).toBe('lost')
    expect(connection.restarting.value).toBe(true)
    // Back: Online, and expecting no more.
    await vi.advanceTimersByTimeAsync(250)
    await opens()
    expect(connection.restarting.value).toBe(true)
    says()
    expect(connection.state.value).toBe('online')
    expect(connection.restarting.value).toBe(false)
    fake.last('status').drop(1001)
    expect(connection.restarting.value, 'a later loss is a loss').toBe(false)
  })

  it('is Restarting from a loss already under way, and is Lost alone once the restart lapses', async () => {
    const { connection, fake, opens, says } = connecting(document(API_VERSION))
    connection.start()
    await opens()
    says()
    fake.last('status').drop(1001)
    connection.expectRestart()
    expect(connection.restarting.value).toBe(true)
    await vi.advanceTimersByTimeAsync(RESTART_WITHIN - 1)
    expect(connection.restarting.value).toBe(true)
    await vi.advanceTimersByTimeAsync(1)
    expect(connection.restarting.value).toBe(false)
    expect(connection.state.value).toBe('lost')
  })

  it("expects no restart past its time when the server didn't go away", async () => {
    const { connection, fake, opens, says } = connecting(document(API_VERSION))
    connection.start()
    await opens()
    says()
    connection.expectRestart()
    for (let s = 0; s < RESTART_WITHIN; s += 1_000) {
      await vi.advanceTimersByTimeAsync(1_000)
      says()
    }
    fake.last('status').drop(1001)
    expect(connection.state.value).toBe('lost')
    expect(connection.restarting.value).toBe(false)
    // Expected again, its time starts again.
    connection.expectRestart()
    expect(connection.restarting.value).toBe(true)
    await vi.advanceTimersByTimeAsync(RESTART_WITHIN / 2)
    connection.expectRestart()
    await vi.advanceTimersByTimeAsync(RESTART_WITHIN / 2)
    expect(connection.restarting.value).toBe(true)
  })

  it('forgets a restart its confirmation refused: a loss after it is Lost alone', async () => {
    const { connection, fake, opens, says } = connecting(document(API_VERSION))
    connection.start()
    await opens()
    says()
    connection.expectRestart()
    connection.forgetRestart()
    fake.last('status').drop(1001)
    expect(connection.state.value).toBe('lost')
    expect(connection.restarting.value).toBe(false)
    // Forgotten while the server is away: no longer Restarting, and its lapse gone.
    connection.expectRestart()
    expect(connection.restarting.value).toBe(true)
    connection.forgetRestart()
    expect(connection.restarting.value).toBe(false)
  })

  it('is Lost when no server answers at all, after 3 s', () => {
    const { connection, fake } = connecting(document(API_VERSION))
    connection.start()
    fake.last('status').drop()
    vi.advanceTimersByTime(2_999)
    expect(connection.state.value).toBe('waiting')
    vi.advanceTimersByTime(1)
    expect(connection.state.value).toBe('lost')
  })

  it("is a Mismatch while the server's version isn't the app's, read again at each opening", async () => {
    const { connection, fake, opens, says } = connecting(document('0.2.0'), document(API_VERSION))
    connection.start()
    await opens()
    expect([connection.state.value, connection.version.value]).toEqual(['mismatch', '0.2.0'])
    says()
    expect(connection.state.value).toBe('mismatch')
    // Lost is said first, as the server isn't there to mismatch.
    fake.last('status').drop()
    expect(connection.state.value).toBe('lost')
    await vi.advanceTimersByTimeAsync(250)
    await opens()
    says()
    expect([connection.state.value, connection.version.value]).toEqual(['online', API_VERSION])
  })

  it("is no Mismatch when the version can't be read, nor when the document has none", async () => {
    const refused: Recorded = { status: 500, type: 'text/plain', body: 'no' }
    const { connection, fake, opens, says } = connecting(document('0.2.0'), refused, document(7))
    connection.start()
    await opens()
    says()
    expect(connection.state.value).toBe('mismatch')
    // At each opening the server may be another: a version unread is no mismatch.
    for (const wait of [250, 500]) {
      fake.last('status').drop()
      await vi.advanceTimersByTimeAsync(wait)
      await opens()
      says()
      expect([connection.state.value, connection.version.value]).toEqual(['online', undefined])
    }
  })

  it('keeps the last version read while it reads again, though a read is given up', async () => {
    const { connection, fake, opens, says } = connecting(document('0.2.0'), 'silent')
    connection.start()
    await opens()
    for (const wait of [250, 500]) {
      fake.last('status').drop()
      await vi.advanceTimersByTimeAsync(wait)
      await opens()
      says()
      expect([connection.state.value, connection.version.value]).toEqual(['mismatch', '0.2.0'])
    }
    connection.stop()
    await vi.advanceTimersByTimeAsync(0)
    expect(connection.version.value).toBe('0.2.0')
  })

  it('gives up a version still being read when the socket opens again, or the connection stops', async () => {
    const { connection, fake, opens, asked } = connecting('silent')
    connection.start()
    await opens()
    fake.last('status').drop()
    await vi.advanceTimersByTimeAsync(250)
    await opens()
    expect(asked.map((request) => request.signal.aborted)).toEqual([true, false])
    connection.stop()
    expect(asked[1]?.signal.aborted).toBe(true)
  })

  it('leaves the socket when stopped, its state kept, and starts again when asked', async () => {
    const { connection, fake, opens, says } = connecting(document(API_VERSION))
    connection.start()
    await opens()
    says()
    connection.stop()
    expect(fake.last('status').closedBy?.code).toBe(1000)
    vi.advanceTimersByTime(10_000)
    expect(connection.state.value).toBe('online')
    connection.start()
    expect(fake.opened).toHaveLength(2)
  })

  it('is given by the app, and started by the first that asks for it', async () => {
    const { connection, fake } = connecting(document(API_VERSION))
    let given: Connection | undefined
    const asking = defineComponent({
      setup() {
        given = useConnection()
        return () => h('p')
      },
    })
    const app = createApp(asking).provide(CONNECTION, connection)
    app.mount(globalThis.document.createElement('div'))
    expect(given).toBe(connection)
    expect(fake.opened).toHaveLength(1)
    app.unmount()
    const alone = createApp(asking)
    alone.config.warnHandler = () => undefined
    expect(() => alone.mount(globalThis.document.createElement('div'))).toThrow(
      'no connection was provided',
    )
    await Promise.resolve()
  })
})
