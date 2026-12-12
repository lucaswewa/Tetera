// The live view's ROI made the camera's own (P4.06a′): a region of the frame, in its pixels,
// turned into a region of the sensor, in the mode's pixels before binning, as the camera's `roi`
// takes it. Pure, so its properties are tested without a page.

/** A region in whole pixels. */
export interface Region {
  readonly x: number
  readonly y: number
  readonly width: number
  readonly height: number
}

/** How the camera reads its sensor out now. */
export interface Readout {
  /** The mode's sensor, its pixels. */
  readonly sensor: { readonly width: number; readonly height: number }
  /** The region read out, before binning; the whole sensor when null. */
  readonly roi: Region | null
  /** The binning, across and down. */
  readonly binning: { readonly x: number; readonly y: number }
  /** The steps an ROI's corner and size come in, across and down. */
  readonly step: readonly [number, number]
}

/** `low` and `high`, `low` at 0 or more, widened outward to multiples of `step`, `high` held
 * within `most`, the largest multiple of `step` the side holds; at least a step long. */
function widened(low: number, high: number, step: number, side: number): [number, number] {
  const most = Math.floor(side / step) * step
  let from = Math.floor(low / step) * step
  let to = Math.min(most, Math.ceil(high / step) * step)
  if (to - from < step) {
    // Narrower than a step at the sensor's edge: the step nearest it.
    from = Math.min(from, most - step)
    to = from + step
  }
  return [from, to]
}

/**
 * The camera's ROI for `region` of the frame: its pixels unbinned, offset by the region the
 * camera reads out now, widened outward to the camera's step, and held inside the mode's
 * sensor. A region already on the step comes back as it is.
 */
export function sensorRegion(region: Region, now: Readout): Region {
  const at = now.roi ?? { x: 0, y: 0, ...now.sensor }
  const left = at.x + region.x * now.binning.x
  const top = at.y + region.y * now.binning.y
  const [x0, x1] = widened(left, left + region.width * now.binning.x, now.step[0], now.sensor.width)
  const [y0, y1] = widened(top, top + region.height * now.binning.y, now.step[1], now.sensor.height)
  return { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }
}
