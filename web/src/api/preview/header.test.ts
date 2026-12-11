// A preview frame's header (P4.05a, ADR-0019 §3): each field, both lengths and a longer one, and
// what isn't a frame refused, with why.
import { describe, expect, it } from 'vitest'
import { frameBytes, header } from '../../../test/preview'
import { FrameError, readFrame } from './header'

const JPEG = Uint8Array.of(0xff, 0xd8, 9, 8, 7, 6, 0xff, 0xd9)

describe("a preview frame's header", () => {
  it('reads each field of a 72-byte header, and the JPEG after it', () => {
    const said = header({
      sequence: 469,
      exposureStart: 123_360_000_000,
      exposureEnd: 123_370_000_000,
      exposureEndUtc: 1_797_023_718_078_577,
      sentUtc: 1_797_023_718_499_583,
      width: 1920,
      height: 1280,
      quality: 60,
      lowered: true,
      latency: 373.447,
    })
    const frame = readFrame(frameBytes({ ...said, jpeg: JPEG }))
    expect(frame.header).toEqual(said)
    expect([...frame.jpeg]).toEqual([...JPEG])
  })

  it('reads a 64-byte header, without the latency, and skips what a longer one adds', () => {
    const short = readFrame(frameBytes({ length: 64, latency: 12, jpeg: JPEG }))
    expect(short.header.latency).toBeUndefined()
    expect([...short.jpeg]).toEqual([...JPEG])
    const long = readFrame(frameBytes({ length: 80, latency: 12, sequence: 7, jpeg: JPEG }))
    expect([long.header.sequence, long.header.latency]).toEqual([7, 12])
    expect([...long.jpeg]).toEqual([...JPEG])
  })

  it('has no latency before any frame was acknowledged, and reads only the flag it knows', () => {
    const frame = readFrame(frameBytes({ latency: undefined, lowered: false }))
    expect(frame.header.latency).toBeUndefined()
    expect(frame.header.lowered).toBe(false)
    expect(readFrame(frameBytes({ flags: 0b10 })).header.lowered).toBe(false)
    expect(readFrame(frameBytes({ flags: 0b11 })).header.lowered).toBe(true)
  })

  it('takes the JPEG by its length, not all that follows', () => {
    const frame = readFrame(frameBytes({ jpeg: JPEG, payload: 5 }))
    expect([...frame.jpeg]).toEqual([...JPEG.slice(0, 5)])
  })

  it("refuses what isn't a frame it can read, and says why", () => {
    const refused = (message: ArrayBuffer) => {
      try {
        readFrame(message)
      } catch (e) {
        expect(e).toBeInstanceOf(FrameError)
        return (e as Error).message
      }
      throw new Error('read')
    }
    expect(refused(new ArrayBuffer(63))).toBe('a message of 63 bytes is shorter than a header')
    expect(refused(frameBytes({ magic: 'TPV2' }))).toBe('not a preview frame: it starts "TPV2"')
    expect(refused(frameBytes({ format: 2 }))).toBe("its payload's format, 2, isn't JPEG")
    expect(refused(frameBytes({ length: 60, jpeg: new Uint8Array(8) }))).toBe(
      "its header's length, 60, isn't within the message",
    )
    const long = frameBytes({ jpeg: JPEG })
    new DataView(long).setUint16(4, 81, true)
    expect(refused(long)).toBe("its header's length, 81, isn't within the message")
    expect(refused(frameBytes({ jpeg: JPEG, payload: 9 }))).toBe(
      "its JPEG of 9 bytes runs past the message's end",
    )
  })
})
