// A preview frame as the server sends it (P4.05a, ADR-0019 §3): a header, little-endian, then
// the JPEG. The header is 112 bytes; 96 from before it said how the frame was steadied (P5.06c),
// 72 from before it said what the frame shows (P4.05b), or 64 from before the latency was added.
// A longer one is read as far as it is known, so fields can be added at its end.

/** What starts every frame's header. */
export const MAGIC = 'TPV1'

/** The shortest header, P1.14b's, without the latency. */
export const SHORT_HEADER = 64

/** The payload's format: JPEG, the only one. */
export const JPEG = 1

/** The latency before any frame was acknowledged. */
export const NO_LATENCY = 0xffff_ffff

/** The header's length once it says what the frame shows. */
export const SHOWN_HEADER = 96

/** The header's length once it says how the frame was steadied (P5.06c). */
export const STEADY_HEADER = 112

/** What the steadier was doing (P5.06c), by its byte: switched off; learning the vibration;
 * matching each frame to its reference; that, and its ripple taken out too; or passing the
 * frame through, blank or moving. */
export const STEADY_STATES = ['off', 'learning', 'steady', 'straight', 'passed'] as const
export type SteadyState = (typeof STEADY_STATES)[number]

/** How a frame was steadied against the microscope's vibration (P5.06c). */
export interface FrameSteady {
  readonly state: SteadyState
  /** The vibration's amplitude, the camera's frame's pixels, along x and y; 0 until known. */
  readonly amplitude: { readonly x: number; readonly y: number }
  /** Its frequency, Hz; undefined until found. */
  readonly frequency: number | undefined
}

/** What a frame shows, in the camera's frame's pixels (P4.05b). */
export interface FrameShown {
  /** The whole frame's size. */
  readonly frame: { readonly width: number; readonly height: number }
  /** The region of it the preview was made from: the whole frame when none was asked for. */
  readonly region: {
    readonly x: number
    readonly y: number
    readonly width: number
    readonly height: number
  }
}

/** A frame's header, its times as numbers: nanoseconds and microseconds stay exact below 2⁵³. */
export interface FrameHeader {
  /** Its sequence number, from the camera. */
  readonly sequence: number
  /** Its exposure's start and end, ns on the instrument's clock. */
  readonly exposureStart: number
  readonly exposureEnd: number
  /** Its exposure's end, and when it was sent, µs since the Unix epoch, through the instrument
   * clock's one mapping to UTC: their difference is the time it waited on the server. */
  readonly exposureEndUtc: number
  readonly sentUtc: number
  /** The image's size, pixels. */
  readonly width: number
  readonly height: number
  /** The JPEG's quality, 1 to 100. */
  readonly quality: number
  /** Whether the slow link lowered it. */
  readonly lowered: boolean
  /** The last frame acknowledged before it was sent, from its exposure's end to its
   * acknowledgement, ms on the server's clock; undefined before any, or in a short header. */
  readonly latency: number | undefined
  /** What it shows; undefined from a server before P4.05b. */
  readonly shown: FrameShown | undefined
  /** How it was steadied; undefined from a server before P5.06c, or a state this app doesn't
   * know. */
  readonly steady: FrameSteady | undefined
}

/** A frame: its header, and its JPEG, a view into the message. */
export interface Frame {
  readonly header: FrameHeader
  readonly jpeg: Uint8Array
}

/** A message that isn't a preview frame this app can read. */
export class FrameError extends Error {
  override readonly name = 'FrameError'
}

/** Reads `message` as a frame; a `FrameError` says why it isn't one. */
export function readFrame(message: ArrayBuffer): Frame {
  if (message.byteLength < SHORT_HEADER) {
    throw new FrameError(`a message of ${message.byteLength} bytes is shorter than a header`)
  }
  const view = new DataView(message)
  const magic = String.fromCharCode(...new Uint8Array(message, 0, 4))
  if (magic !== MAGIC)
    throw new FrameError(`not a preview frame: it starts ${JSON.stringify(magic)}`)
  const length = view.getUint16(4, true)
  if (length < SHORT_HEADER || length > message.byteLength) {
    throw new FrameError(`its header's length, ${length}, isn't within the message`)
  }
  const format = view.getUint16(6, true)
  if (format !== JPEG) throw new FrameError(`its payload's format, ${format}, isn't JPEG`)
  const payload = view.getUint32(60, true)
  if (length + payload > message.byteLength) {
    throw new FrameError(`its JPEG of ${payload} bytes runs past the message's end`)
  }
  const big = (at: number) => Number(view.getBigUint64(at, true))
  const latency = length >= 68 ? view.getUint32(64, true) : NO_LATENCY
  const u32 = (at: number) => view.getUint32(at, true)
  // A frame of no size says nothing is known of what it shows.
  const shown =
    length >= SHOWN_HEADER && u32(72) > 0 && u32(76) > 0
      ? {
          frame: { width: u32(72), height: u32(76) },
          region: { x: u32(80), y: u32(84), width: u32(88), height: u32(92) },
        }
      : undefined
  const said = length >= STEADY_HEADER ? STEADY_STATES[view.getUint8(96)] : undefined
  const f32 = (at: number) => view.getFloat32(at, true)
  const steady =
    said === undefined
      ? undefined
      : {
          state: said,
          amplitude: { x: f32(100), y: f32(104) },
          frequency: f32(108) > 0 ? f32(108) : undefined,
        }
  return {
    header: {
      sequence: big(8),
      exposureStart: big(16),
      exposureEnd: big(24),
      exposureEndUtc: big(32),
      sentUtc: big(40),
      width: view.getUint32(48, true),
      height: view.getUint32(52, true),
      quality: view.getUint8(56),
      lowered: (view.getUint8(57) & 1) === 1,
      latency: latency === NO_LATENCY ? undefined : latency / 1000,
      shown,
      steady,
    },
    jpeg: new Uint8Array(message, length, payload),
  }
}
