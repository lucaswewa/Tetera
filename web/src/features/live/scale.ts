// The live view in µm (P4.06c′, ADR-0041): a frame pixel's size at the sample, the calibration's
// or nominal, as the workflows take it; the scale bar's length; and a pixel's place from the
// frame's middle. And the stage's move that centres a point (P4.06c″). Pure, so each is tested
// without a page.
import type { Matrix } from '../../api/calibration'
import type { Point, Size } from './view'

/** A camera mode, as the camera's capabilities give it. */
export interface Mode {
  readonly id: number
  /** The sensor's width read out, pixels. */
  readonly width: number
  readonly height: number
  /** A pixel's size on the sensor in this mode, µm, if the camera says it. */
  readonly pixel_um?: number | null
}

/** How the camera reads its sensor out. */
export interface Readout {
  /** The camera's modes, the first its whole sensor. */
  readonly modes: readonly Mode[]
  /** The mode it reads out in, by its number. */
  readonly mode: number
  /** Its binning, on top of the mode's. */
  readonly binning: { readonly x: number; readonly y: number }
}

/** What a frame pixel's size comes from. */
export interface Optics extends Readout {
  /** The objective's magnification; undefined with none fitted. */
  readonly magnification: number | undefined
  /** A sensor pixel at the sample, µm, unbinned, as the calibration for the objective fitted
   * measured it; undefined without one. */
  readonly calibrated: number | undefined
}

/** A frame pixel at the sample, µm, across and down; nominal unless a calibration measured it. */
export interface FramePixel {
  readonly x: number
  readonly y: number
  readonly nominal: boolean
}

/** The sensor's pixels, unbinned, to a frame pixel, across and down: the first mode's width over
 * the mode's, times the binning. None for a mode it doesn't know. */
function sensorPixels({ modes, mode, binning }: Readout): Point | undefined {
  const whole = modes[0]
  const now = modes.find((m) => m.id === mode)
  if (whole === undefined || now === undefined) return undefined
  return {
    x: (whole.width / now.width) * binning.x,
    y: (whole.height / now.height) * binning.y,
  }
}

/**
 * A frame pixel's size at the sample: a sensor pixel's, unbinned, times the first mode's width
 * over the mode's and times the binning, as the workflows take it. The sensor pixel is the
 * calibration's, or nominally the first mode's pitch over the objective's magnification. None
 * without an objective, or without the sensor's pitch and a calibration.
 */
export function framePixel(optics: Optics): FramePixel | undefined {
  const per = sensorPixels(optics)
  const { magnification, calibrated } = optics
  if (per === undefined || magnification === undefined) return undefined
  const pitch = optics.modes[0]?.pixel_um ?? undefined
  const sensor = calibrated ?? (pitch === undefined ? undefined : pitch / magnification)
  if (sensor === undefined || !(sensor > 0)) return undefined
  return { x: sensor * per.x, y: sensor * per.y, nominal: calibrated === undefined }
}

/** The shortest a scale bar is, CSS pixels. */
export const LEAST = 60

/** The scale bar's length, µm: of 1, 2 or 5 × 10ⁿ, the shortest that is at least `least` CSS
 * pixels long at `perPixel` µm a CSS pixel. */
export function barLength(perPixel: number, least = LEAST): number | undefined {
  if (!(perPixel > 0) || !Number.isFinite(perPixel)) return undefined
  const wanted = least * perPixel
  // A hair under, so a length that is exactly enough isn't lost to rounding.
  const enough = wanted * (1 - 1e-9)
  for (let power = Math.floor(Math.log10(wanted)); ; power++) {
    for (const leading of [1, 2, 5]) {
      const length = Number((leading * 10 ** power).toPrecision(1))
      if (length >= enough) return length
    }
  }
}

/** Pixel `pixel`'s middle, from the middle of a frame `frame` in size, µm, right and down. */
export function fromMiddle(pixel: Point, frame: Size, size: FramePixel): Point {
  return {
    x: (pixel.x + 0.5 - frame.width / 2) * size.x,
    y: (pixel.y + 0.5 - frame.height / 2) * size.y,
  }
}

/** The decimal places a length in µm is shown with, so a step of `pixel` µm shows. */
export const places = (pixel: number): number => Math.max(0, Math.ceil(-Math.log10(pixel)))

/**
 * The stage's move, µm, that brings the frame's point `at`, in its pixels, to the frame's middle:
 * its offset from the middle, taken to the sensor's pixels, unbinned, then through `matrix`, the
 * calibration's `camera_to_stage`, as `M · p`, as the SDK's `to_stage` takes it. None for a mode
 * it doesn't know.
 */
export function centring(
  at: Point,
  frame: Size,
  readout: Readout,
  matrix: Matrix,
): Point | undefined {
  const per = sensorPixels(readout)
  if (per === undefined) return undefined
  const across = (at.x - frame.width / 2) * per.x
  const down = (at.y - frame.height / 2) * per.y
  const [[a = 0, b = 0] = [], [c = 0, d = 0] = []] = matrix
  return { x: a * across + b * down, y: c * across + d * down }
}
