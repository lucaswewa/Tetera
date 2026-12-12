// Covers: src/api/
// The Things' sockets and the connection against a real server (P4.03b, ADR-0039), from Node,
// whose WebSocket is the browser's: the status Thing's status each second, Online at the app's
// version; a name the server won't observe refused alone; Lost within 3 s of a server stopping
// or falling silent, and Online again when it is back, what was followed observed again without
// being followed anew.

import { expect, test } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { Connection, SILENCE } from '../src/api/connection.ts'
import { Sockets } from '../src/api/sockets.ts'
import { API_VERSION } from '../src/api/version.ts'
import { removeServer, startServer, type Server } from './server.ts'

/** A server of the test's own, and the client, sockets and connection to it; all ended after. */
async function connected(use: (parts: Parts) => Promise<void>) {
  const parts = { server: await startServer() } as Parts
  parts.api = new Api(parts.server.url)
  parts.sockets = new Sockets(parts.server.url)
  parts.connection = new Connection(parts.api, parts.sockets)
  try {
    await use(parts)
  } finally {
    parts.connection.stop()
    await parts.server.stop()
    await removeServer(parts.server)
  }
}

interface Parts {
  server: Server
  api: Api
  sockets: Sockets
  connection: Connection
}

/** The connection's state, as `expect.poll` reads it, within `ms`. */
const state = (connection: Connection, ms = 10_000) =>
  expect.poll(() => connection.state.value, { timeout: ms, intervals: [20] })

test("the status Thing's status comes each second, and the connection is Online at the app's version", async () => {
  await connected(async ({ sockets, connection }) => {
    const times: number[] = []
    const leave = sockets.follow(
      'status',
      { properties: ['status'] },
      {
        property: () => times.push(performance.now()),
      },
    )
    connection.start()
    await state(connection).toBe('online')
    // Read as the connection opened: it may come after the status's first word, under load.
    await expect.poll(() => connection.version.value, { timeout: 10_000 }).toBe(API_VERSION)
    await expect.poll(() => times.length, { timeout: 5_000 }).toBeGreaterThanOrEqual(3)
    const gaps = times.slice(1).map((time, at) => time - (times[at] ?? 0))
    for (const gap of gaps) expect(gap).toBeGreaterThan(800)
    for (const gap of gaps) expect(gap).toBeLessThan(SILENCE)
    leave()
  })
})

test('a name the server will not observe is refused alone, and the others are observed', async () => {
  await connected(async ({ api, sockets }) => {
    const refused: string[] = []
    const streaming: unknown[] = []
    let opened = 0
    const leave = sockets.follow(
      'camera',
      { properties: ['exposure', 'streaming'] },
      {
        opened: () => opened++,
        refused: (name, why) => refused.push(`${name}: ${why}`),
        property: (name, value) => {
          if (name === 'streaming') streaming.push(value)
        },
      },
    )
    await expect.poll(() => opened).toBe(1)
    await expect.poll(() => refused).toEqual(["exposure: Property 'exposure' is not observable."])
    await act(api, '/camera/start_streaming', {})
    await act(api, '/camera/stop_streaming', {})
    await expect.poll(() => streaming).toEqual([true, false])
    leave()
  })
})

test('a stopped server is Lost at once; started again on its port, Online, and followed again', async () => {
  await connected(async (parts) => {
    const { connection, sockets } = parts
    const positions: unknown[] = []
    let opened = 0
    sockets.follow(
      'stage',
      { properties: ['position'] },
      {
        opened: () => opened++,
        property: (_, value) => positions.push(value),
      },
    )
    connection.start()
    await state(connection).toBe('online')
    await expect.poll(() => opened).toBe(1)

    const stopping = performance.now()
    expect(await parts.server.stop()).toBe(0)
    await state(connection, SILENCE).toBe('lost')
    const lost = performance.now() - stopping
    test.info().annotations.push({ type: 'lost after', description: `${Math.round(lost)} ms` })
    expect(sockets.isOpen('stage')).toBe(false)

    parts.server = await startServer({ folder: parts.server.folder, port: parts.server.port })
    await state(connection, 20_000).toBe('online')
    await expect.poll(() => opened, { timeout: 20_000 }).toBe(2)
    // The stage's socket asked again for the position, which it was never told to follow anew.
    positions.length = 0
    await act(parts.api, '/stage/move_to', { x: 2_100, y: 2_000, z: 1_002, speed: 1_000 })
    await expect.poll(() => positions.length).toBeGreaterThan(0)
  })
})

test('a server that falls silent, its sockets open, is Lost after 3 s, and Online when it speaks', async () => {
  await connected(async ({ server, connection }) => {
    connection.start()
    await state(connection).toBe('online')
    process.kill(server.pid, 'SIGSTOP')
    try {
      const silent = performance.now()
      await state(connection, SILENCE + 1_500).toBe('lost')
      const after = performance.now() - silent
      expect(after).toBeGreaterThan(SILENCE - 1_000)
      test.info().annotations.push({ type: 'lost after', description: `${Math.round(after)} ms` })
    } finally {
      process.kill(server.pid, 'SIGCONT')
    }
    await state(connection, 5_000).toBe('online')
  })
})
