import { describe, expect, it } from 'vitest'
import { CAPABILITIES } from '../../../test/camera'
import { barLength, places } from '../../ui/scale'
import { centring, fromMiddle, framePixel, type Optics } from './scale'

/** The virtual camera's modes: the whole sensor, 912 × 608 at 2.4 µm, and binned 2 × 2 and 3 × 3. */
const MODES = CAPABILITIES.modes
const optics = (more: Partial<Optics> = {}): Optics => ({
  modes: MODES,
  mode: 0,
  binning: { x: 1, y: 1 },
  magnification: 20,
  calibrated: undefined,
  ...more,
})

describe("a frame pixel's size", () => {
  it('is nominally the sensor pitch over the magnification, in the whole sensor', () => {
    const size = framePixel(optics())!
    expect(size.nominal).toBe(true)
    expect(size.x).toBeCloseTo(0.12, 12)
    expect(size.y).toBeCloseTo(0.12, 12)
    expect(framePixel(optics({ magnification: 10 }))!.x).toBeCloseTo(0.24, 12)
  })

  it("grows with a mode's binning and the camera's own, across and down apart", () => {
    // Binned 2 × 2 by the mode, 456 × 304, and 3 × 3, 304 × 202: down, 608 / 202.
    expect(framePixel(optics({ mode: 1 }))!.x).toBeCloseTo(0.24, 12)
    expect(framePixel(optics({ mode: 2 }))!.x).toBeCloseTo(0.36, 12)
    expect(framePixel(optics({ mode: 2 }))!.y).toBeCloseTo((0.12 * 608) / 202, 12)
    const binned = framePixel(optics({ mode: 1, binning: { x: 2, y: 3 } }))!
    expect([binned.x, binned.y].map((v) => Number(v.toFixed(12)))).toEqual([0.48, 0.72])
  })

  it("is the calibration's sensor pixel when there is one, scaled the same way, and not nominal", () => {
    const size = framePixel(optics({ mode: 1, binning: { x: 2, y: 2 }, calibrated: 0.1187 }))!
    expect(size.nominal).toBe(false)
    expect(size.x).toBeCloseTo(0.1187 * 2 * 2, 12)
    expect(size.y).toBeCloseTo(0.1187 * 2 * 2, 12)
    // The calibration's, even for a camera that doesn't say its pitch.
    const unsaid = MODES.map((m) => ({ ...m, pixel_um: null }))
    expect(framePixel(optics({ modes: unsaid, calibrated: 0.1187 }))!.x).toBeCloseTo(0.1187, 12)
  })

  it("is none without an objective, a mode it knows, or the sensor's pitch and a calibration", () => {
    expect(framePixel(optics({ magnification: undefined }))).toBeUndefined()
    expect(framePixel(optics({ magnification: undefined, calibrated: 0.12 }))).toBeUndefined()
    expect(framePixel(optics({ mode: 7 }))).toBeUndefined()
    expect(framePixel(optics({ modes: [] }))).toBeUndefined()
    const unsaid = MODES.map((m) => ({ ...m, pixel_um: null }))
    expect(framePixel(optics({ modes: unsaid }))).toBeUndefined()
    expect(framePixel(optics({ calibrated: 0 }))).toBeUndefined()
  })
})

describe("the scale bar's length", () => {
  it('is 1, 2 or 5 × 10ⁿ µm, the shortest at least 60 CSS pixels long', () => {
    // µm a CSS pixel, and the length: 60 of them, or the next 1, 2 or 5.
    const cases: [number, number][] = [
      [0.12, 10],
      [1 / 60, 1],
      [0.0167, 2],
      [0.034, 5],
      [0.1, 10],
      [0.2, 20],
      [0.84, 100],
      [1.2, 100],
      [2.4, 200],
      [5, 500],
      [8.4, 1_000],
      [100, 10_000],
      [0.001, 0.1],
      [0.0009, 0.1],
      [0.002, 0.2],
      // 60 of them come to 500.00000000000006: exactly enough, but for rounding.
      [500 / 60, 500],
    ]
    for (const [perPixel, length] of cases)
      expect([perPixel, barLength(perPixel)]).toEqual([perPixel, length])
  })

  it('keeps its least, and has none for no size', () => {
    expect(barLength(0.12, 100)).toBe(20)
    for (const bad of [0, -1, Number.NaN, Number.POSITIVE_INFINITY])
      expect(barLength(bad)).toBeUndefined()
  })
})

describe("a pixel's place in µm", () => {
  it("is its middle's, from the frame's middle, right and down", () => {
    const frame = { width: 912, height: 608 }
    const size = { x: 0.24, y: 0.3, nominal: true }
    const at = fromMiddle({ x: 0, y: 607 }, frame, size)
    expect(at.x).toBeCloseTo(-455.5 * 0.24, 12)
    expect(at.y).toBeCloseTo(303.5 * 0.3, 12)
    expect(fromMiddle({ x: 456, y: 304 }, frame, size)).toEqual({ x: 0.5 * 0.24, y: 0.5 * 0.3 })
  })

  it("is shown to as many places as a pixel's step needs", () => {
    expect([2.4, 1, 0.5, 0.12, 0.1, 0.024, 0.0099].map(places)).toEqual([0, 0, 1, 1, 1, 2, 3])
  })
})

describe("the stage's move that centres a point", () => {
  const FRAME = { width: 456, height: 304 }
  const still = { modes: MODES, mode: 0, binning: { x: 1, y: 1 } }
  /** The move for the point `across` and `down` of the frame's middle. */
  const move = (
    across: number,
    down: number,
    readout = still,
    matrix = [
      [0.12, 0],
      [0, 0.12],
    ],
  ) => {
    const at = { x: FRAME.width / 2 + across, y: FRAME.height / 2 + down }
    const { x, y } = centring(at, FRAME, readout, matrix)!
    return [x, y].map((v) => Number(v.toFixed(9)) + 0)
  }

  it("is its offset from the middle, through the calibration's matrix, rows before columns", () => {
    expect(move(0, 0)).toEqual([0, 0])
    expect(move(100, -50)).toEqual([12, -6])
    // Turned by 90°: the image's columns run along the stage's y, its rows against its x. The
    // other way round, `p · M`, would go to (−6, −12).
    const turned = [
      [0, -0.12],
      [0.12, 0],
    ]
    expect(move(100, -50, still, turned)).toEqual([6, 12])
  })

  it("is taken to the sensor's pixels, unbinned, by the mode and the camera's binning, across and down apart", () => {
    expect(move(100, -50, { ...still, mode: 1 })).toEqual([24, -12])
    expect(move(100, -50, { ...still, mode: 1, binning: { x: 2, y: 3 } })).toEqual([48, -36])
    expect(move(0, 101, { ...still, mode: 2 })).toEqual([0, 36.48])
  })

  it('is none in a mode the camera has not', () => {
    const at = { x: 0, y: 0 }
    expect(
      centring(at, FRAME, { ...still, mode: 7 }, [
        [1, 0],
        [0, 1],
      ]),
    ).toBeUndefined()
  })
})
