// The preview by hand (P4.05a): workers that keep what the page posts them and tell it what the
// test says; bitmaps that know whether they were closed; frames' headers, and their bytes as the
// server sends them (ADR-0019 §3).
import type { Previews, WorkerLike } from '../src/api/preview/client'
import { NO_LATENCY, STEADY_STATES, type FrameHeader } from '../src/api/preview/header'
import type { FromWorker, ToWorker } from '../src/api/preview/stream'

/** A worker by hand. */
export class FakeWorker implements WorkerLike {
  readonly posted: ToWorker[] = []
  onmessage: ((event: MessageEvent<FromWorker>) => void) | null = null
  terminated = false

  /** Kept as the worker would get it: cloned, which a reactive proxy can't be. */
  postMessage(message: ToWorker): void {
    this.posted.push(structuredClone(message))
  }

  terminate(): void {
    this.terminated = true
  }

  /** The worker tells the page `message`. */
  tell(message: FromWorker): void {
    this.onmessage?.({ data: message } as MessageEvent<FromWorker>)
  }

  /** What the page posted, by kind. */
  kinds(): string[] {
    return this.posted.map((message) => message.kind)
  }
}

/** Previews whose workers are by hand, kept in `workers`. */
export function fakePreviews() {
  const workers: FakeWorker[] = []
  const previews: Previews = {
    url: 'ws://tetera.test/preview/stream',
    worker: () => {
      const worker = new FakeWorker()
      workers.push(worker)
      return worker
    },
  }
  return { previews, workers, last: () => workers.at(-1)! }
}

/** A bitmap by hand, `width` × `height`, that knows whether it was closed. */
export class FakeBitmap {
  closed = false
  constructor(
    readonly width = 456,
    readonly height = 304,
  ) {}
  close(): void {
    this.closed = true
  }
}

export const bitmap = (width?: number, height?: number) =>
  new FakeBitmap(width, height) as FakeBitmap & ImageBitmap

/** A frame's header, as `readFrame` gives it. */
export function header(given: Partial<FrameHeader> = {}): FrameHeader {
  return {
    sequence: 0,
    exposureStart: 85_090_000_000,
    exposureEnd: 85_100_000_000,
    exposureEndUtc: 1_797_023_718_078_577,
    sentUtc: 1_797_023_718_099_583,
    width: 456,
    height: 304,
    quality: 80,
    lowered: false,
    latency: undefined,
    shown: undefined,
    steady: undefined,
    ...given,
  }
}

/** What a frame's bytes say, beyond its header: how they may be wrong. */
export interface Bytes extends Partial<FrameHeader> {
  readonly magic?: string
  /** The header's length: 112, 96, 72, 64, or more. */
  readonly length?: number
  readonly format?: number
  /** The payload's length, as the header says it. */
  readonly payload?: number
  /** The flags' byte, whole. */
  readonly flags?: number
  readonly jpeg?: Uint8Array
}

/** A frame's bytes, as the server sends them. */
export function frameBytes(given: Bytes = {}): ArrayBuffer {
  const said = header(given)
  const length = given.length ?? 112
  const jpeg = given.jpeg ?? Uint8Array.of(0xff, 0xd8, 1, 2, 3, 0xff, 0xd9)
  const message = new ArrayBuffer(length + jpeg.length)
  const view = new DataView(message)
  const magic = given.magic ?? 'TPV1'
  for (let i = 0; i < 4; i += 1) view.setUint8(i, magic.charCodeAt(i))
  view.setUint16(4, length, true)
  view.setUint16(6, given.format ?? 1, true)
  view.setBigUint64(8, BigInt(said.sequence), true)
  view.setBigUint64(16, BigInt(said.exposureStart), true)
  view.setBigUint64(24, BigInt(said.exposureEnd), true)
  view.setBigUint64(32, BigInt(said.exposureEndUtc), true)
  view.setBigUint64(40, BigInt(said.sentUtc), true)
  view.setUint32(48, said.width, true)
  view.setUint32(52, said.height, true)
  view.setUint8(56, said.quality)
  view.setUint8(57, given.flags ?? (said.lowered ? 1 : 0))
  view.setUint32(60, given.payload ?? jpeg.length, true)
  if (length >= 68) {
    const latency = said.latency === undefined ? NO_LATENCY : Math.round(said.latency * 1000)
    view.setUint32(64, latency, true)
  }
  if (length >= 96) {
    const { frame, region } = said.shown ?? {
      frame: { width: 0, height: 0 },
      region: { x: 0, y: 0, width: 0, height: 0 },
    }
    const values = [frame.width, frame.height, region.x, region.y, region.width, region.height]
    values.forEach((value, i) => view.setUint32(72 + 4 * i, value, true))
  }
  if (length >= 112) {
    // None said: a state the page doesn't know, so it reads none.
    const steady = said.steady
    view.setUint8(96, steady === undefined ? 0xff : STEADY_STATES.indexOf(steady.state))
    view.setFloat32(100, steady?.amplitude.x ?? 0, true)
    view.setFloat32(104, steady?.amplitude.y ?? 0, true)
    view.setFloat32(108, steady?.frequency ?? 0, true)
  }
  new Uint8Array(message, length).set(jpeg)
  return message
}
