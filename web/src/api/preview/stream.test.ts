// The preview's stream in its worker (P4.05a): the socket opened as binary, the client's whole
// state sent each time with the last frame drawn, each frame read and decoded and handed over;
// what the server refuses, and what isn't a frame; resting, closing, and opening again.
import { flushPromises } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { bitmap, frameBytes, type FakeBitmap } from '../../../test/preview'
import {
  FIRST_RETRY,
  LONGEST_RETRY,
  PreviewStream,
  type FromWorker,
  type SocketLike,
} from './stream'

/** A socket by hand: what it was sent, and whether it was closed. */
class FakeSocket implements SocketLike {
  binaryType: BinaryType = 'blob'
  readyState = 0
  readonly sent: unknown[] = []
  closed = false
  onopen: ((event: Event) => void) | null = null
  onmessage: ((event: MessageEvent) => void) | null = null
  onclose: ((event: CloseEvent) => void) | null = null
  constructor(readonly url: string) {}
  send(data: string) {
    this.sent.push(JSON.parse(data))
  }
  close() {
    this.closed = true
    this.readyState = 2
  }
  /** The server opens it. */
  open() {
    this.readyState = 1
    this.onopen?.(new Event('open'))
  }
  /** The server sends `data`. */
  says(data: unknown) {
    this.onmessage?.({ data } as MessageEvent)
  }
  /** It has closed. */
  ended() {
    this.readyState = 3
    this.onclose?.({} as CloseEvent)
  }
}

/** A stream with its host by hand; `failing` JPEGs don't decode. */
function stream() {
  const sockets: FakeSocket[] = []
  const posted: { message: FromWorker; transfer: Transferable[] | undefined }[] = []
  const timers: { run: () => void; ms: number; cancelled: boolean }[] = []
  let now = 0
  let failing = false
  const decoded: FakeBitmap[] = []
  const it = new PreviewStream({
    open: (url) => {
      const socket = new FakeSocket(url)
      sockets.push(socket)
      return socket
    },
    decode: () => {
      if (failing) return Promise.reject(new Error('not a JPEG'))
      now += 4
      const made = bitmap()
      decoded.push(made)
      return Promise.resolve(made)
    },
    post: (message, transfer) => posted.push({ message, transfer }),
    now: () => now,
    later: (run, ms) => {
      const timer = { run, ms, cancelled: false }
      timers.push(timer)
      return () => (timer.cancelled = true)
    },
  })
  const socket = () => sockets.at(-1)!
  const kinds = () => posted.map((one) => one.message.kind)
  const pending = () => timers.filter((timer) => !timer.cancelled)
  const fail = (yes: boolean) => (failing = yes)
  return { stream: it, sockets, socket, posted, kinds, timers, pending, decoded, fail }
}

const URL_ = 'ws://tetera.test/preview/stream'
const STATE = { width: 800, height: 600 }

describe("the preview's stream", () => {
  it('opens a binary socket, and sends the whole state as it opens, with no frame drawn', () => {
    const { stream: s, socket } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    expect([socket().url, socket().binaryType]).toEqual([URL_, 'arraybuffer'])
    // Nothing while it opens: a socket not yet open would throw.
    s.receive({ kind: 'state', state: { width: 640, height: 480 } })
    expect(socket().sent).toEqual([])
    socket().open()
    expect(socket().sent).toEqual([{ width: 640, height: 480, ack: null }])
  })

  it('reads each frame, decodes it, and hands its bitmap over with its time in the worker', async () => {
    const { stream: s, socket, posted, decoded } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    socket().says(frameBytes({ sequence: 12, latency: 31.5 }))
    await flushPromises()
    expect(posted).toHaveLength(1)
    const { message, transfer } = posted[0]!
    expect(message).toMatchObject({ kind: 'frame', waited: 4, bitmap: decoded[0] })
    expect(message.kind === 'frame' && [message.header.sequence, message.header.latency]).toEqual([
      12, 31.5,
    ])
    expect(transfer).toEqual([decoded[0]])
  })

  it('sends the whole state each time: with each frame drawn, and each change', () => {
    const { stream: s, socket } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    s.receive({ kind: 'drawn', sequence: 12 })
    s.receive({ kind: 'state', state: { width: 400, height: 300, quality: 60 } })
    s.receive({ kind: 'drawn', sequence: 14 })
    expect(socket().sent.slice(1)).toEqual([
      { width: 800, height: 600, ack: 12 },
      { width: 400, height: 300, quality: 60, ack: 12 },
      { width: 400, height: 300, quality: 60, ack: 14 },
    ])
  })

  it('says what the server refused in its words, and goes on', () => {
    const { stream: s, socket, posted } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    socket().says('{"error": "width: 4 is under 16"}')
    socket().says('not json')
    expect(posted.map((one) => one.message)).toEqual([
      { kind: 'refused', why: 'width: 4 is under 16' },
      { kind: 'refused', why: 'not json' },
    ])
    expect(socket().closed).toBe(false)
  })

  it("stops at what isn't a frame, and says why, not opening again", () => {
    const { stream: s, socket, posted, pending } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    socket().says(frameBytes({ magic: 'TPV9' }))
    expect(posted.map((one) => one.message)).toEqual([
      { kind: 'refused', why: 'not a preview frame: it starts "TPV9"' },
    ])
    expect(socket().closed).toBe(true)
    socket().ended()
    expect(pending()).toEqual([])
  })

  it("acknowledges a JPEG that doesn't decode, so the server goes on", async () => {
    const { stream: s, socket, posted, fail } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    fail(true)
    socket().says(frameBytes({ sequence: 3 }))
    await flushPromises()
    expect(posted).toEqual([])
    expect(socket().sent.at(-1)).toEqual({ width: 800, height: 600, ack: 3 })
  })

  it('rests: the socket closed, a frame decoded after it closed; opened again from no frame', async () => {
    const { stream: s, sockets, socket, posted, decoded, pending } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    s.receive({ kind: 'drawn', sequence: 5 })
    socket().says(frameBytes({ sequence: 6 }))
    s.receive({ kind: 'rest' })
    await flushPromises()
    expect(sockets[0]!.closed).toBe(true)
    expect(posted).toEqual([])
    expect(decoded[0]!.closed).toBe(true)
    sockets[0]!.ended()
    expect(pending()).toEqual([])
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    expect(sockets).toHaveLength(2)
    expect(socket().sent).toEqual([{ width: 800, height: 600, ack: null }])
  })

  it('closes: says so once the socket has closed, or at once without one', () => {
    const { stream: s, socket, kinds } = stream()
    s.receive({ kind: 'close' })
    expect(kinds()).toEqual(['closed'])
    s.receive({ kind: 'open', url: URL_, state: STATE })
    socket().open()
    s.receive({ kind: 'close' })
    expect(socket().closed).toBe(true)
    expect(kinds()).toEqual(['closed'])
    socket().ended()
    expect(kinds()).toEqual(['closed', 'closed'])
  })

  it("opens again after a close it didn't ask for: 250 ms, doubling to 10 s, and back after a frame", async () => {
    const { stream: s, sockets, socket, pending } = stream()
    s.receive({ kind: 'open', url: URL_, state: STATE })
    const waits: number[] = []
    for (let n = 0; n < 8; n += 1) {
      socket().ended()
      const [timer] = pending()
      waits.push(timer!.ms)
      timer!.cancelled = true
      timer!.run()
    }
    expect(waits).toEqual([250, 500, 1000, 2000, 4000, 8000, LONGEST_RETRY, LONGEST_RETRY])
    expect(sockets).toHaveLength(9)
    socket().open()
    socket().says(frameBytes())
    await flushPromises()
    socket().ended()
    expect(pending()[0]!.ms).toBe(FIRST_RETRY)
    // Not while resting.
    s.receive({ kind: 'rest' })
    expect(pending()).toEqual([])
  })
})
