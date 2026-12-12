// The live view in µm (P4.06c′, ADR-0041): a frame pixel's size at the sample, the calibration's
// or nominal, as the workflows take it; the scale bar's length; and a pixel's place from the
// frame's middle. Pure, so each is tested without a page.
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

/** What a frame pixel's size comes from. */
export interface Optics {
  /** The camera's modes, the first its whole sensor. */
  readonly modes: readonly Mode[]
  /** The mode it reads out in, by its number. */
  readonly mode: number
  /** Its binning, on top of the mode's. */
  readonly binning: { readonly x: number; readonly y: number }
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

/**
 * A frame pixel's size at the sample: a sensor pixel's, unbinned, times the first mode's width
 * over the mode's and times the binning, as the workflows take it. The sensor pixel is the
 * calibration's, or nominally the first mode's pitch over the objective's magnification. None
 * without an objective, or without the sensor's pitch and a calibration.
 */
export function framePixel(optics: Optics): FramePixel | undefined {
  const whole = optics.modes[0]
  const mode = optics.modes.find((m) => m.id === optics.mode)
  const { magnification, calibrated } = optics
  if (whole === undefined || mode === undefined || magnification === undefined) return undefined
  const pitch = whole.pixel_um ?? undefined
  const sensor = calibrated ?? (pitch === undefined ? undefined : pitch / magnification)
  if (sensor === undefined || !(sensor > 0)) return undefined
  return {
    x: ((sensor * whole.width) / mode.width) * optics.binning.x,
    y: ((sensor * whole.height) / mode.height) * optics.binning.y,
    nominal: calibrated === undefined,
  }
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
