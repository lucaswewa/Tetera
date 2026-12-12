// The ROI's maths (P4.05b′, ADR-0040): a region of the frame in whole pixels, whose statistics
// the server works out. It is placed in the middle of what the view shows, drawn between two
// points, moved, and stretched by a corner; whatever is done to it, it stays inside the frame
// and at least 2 × 2 pixels, so each colour of the camera's mosaic has a site in it.
import { shown, type Box, type Point, type Size, type View } from './view'

/** The least ROI, frame pixels each way: a 2 × 2 cell of the mosaic holds each colour. */
export const LEAST = 2

/** What Shift makes an arrow's step: ten frame pixels. */
export const SHIFTED = 10

/** A corner of the ROI. */
export type Corner = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right'

/** The corners, in the order Tab reaches them. */
export const CORNERS: readonly Corner[] = ['top-left', 'top-right', 'bottom-left', 'bottom-right']

const clamp = (value: number, least: number, most: number) => Math.min(most, Math.max(least, value))

/** `box` in whole pixels, held inside `frame`: no smaller than `LEAST` each way nor larger
 * than the frame, and moved, not cut, to fit. */
export function within(box: Box, frame: Size): Box {
  const width = clamp(Math.round(box.width), LEAST, frame.width)
  const height = clamp(Math.round(box.height), LEAST, frame.height)
  return {
    x: clamp(Math.round(box.x), 0, frame.width - width),
    y: clamp(Math.round(box.y), 0, frame.height - height),
    width,
    height,
  }
}

/** The ROI as first placed: the middle of what `view` shows, half of it each way. */
export function placed(view: View): Box {
  const seen = shown(view) ?? { x: 0, y: 0, ...view.frame }
  const { width, height } = seen
  return within(
    { x: seen.x + width / 4, y: seen.y + height / 4, width: width / 2, height: height / 2 },
    view.frame,
  )
}

/** The ROI between two of the frame's points, as a drag with Shift draws it: each pixel either
 * reaches into, and within the frame. */
export function spanned(from: Point, to: Point, frame: Size): Box {
  const left = clamp(Math.floor(Math.min(from.x, to.x)), 0, frame.width)
  const top = clamp(Math.floor(Math.min(from.y, to.y)), 0, frame.height)
  const right = clamp(Math.ceil(Math.max(from.x, to.x)), 0, frame.width)
  const bottom = clamp(Math.ceil(Math.max(from.y, to.y)), 0, frame.height)
  return within({ x: left, y: top, width: right - left, height: bottom - top }, frame)
}

/** `roi` moved `dx`, `dy` frame pixels, rounded to whole ones, and held inside the frame. */
export function moved(roi: Box, dx: number, dy: number, frame: Size): Box {
  return within({ ...roi, x: roi.x + Math.round(dx), y: roi.y + Math.round(dy) }, frame)
}

/** `roi` with `corner` moved `dx`, `dy` frame pixels, rounded to whole ones: the opposite corner
 * stays, the corner goes no nearer it than `LEAST`, and no further than the frame's edge. */
export function stretched(roi: Box, corner: Corner, dx: number, dy: number, frame: Size): Box {
  let [left, top] = [roi.x, roi.y]
  let [right, bottom] = [roi.x + roi.width, roi.y + roi.height]
  const [x, y] = [Math.round(dx), Math.round(dy)]
  if (corner.endsWith('left')) left = clamp(left + x, 0, right - LEAST)
  else right = clamp(right + x, left + LEAST, frame.width)
  if (corner.startsWith('top')) top = clamp(top + y, 0, bottom - LEAST)
  else bottom = clamp(bottom + y, top + LEAST, frame.height)
  return { x: left, y: top, width: right - left, height: bottom - top }
}

/** What an arrow key moves by, frame pixels: one, or ten with Shift; `undefined` for any other
 * key. */
export function stepOf(event: Pick<KeyboardEvent, 'key' | 'shiftKey'>): Point | undefined {
  const by = event.shiftKey ? SHIFTED : 1
  const steps: Record<string, Point> = {
    ArrowLeft: { x: -by, y: 0 },
    ArrowRight: { x: by, y: 0 },
    ArrowUp: { x: 0, y: -by },
    ArrowDown: { x: 0, y: by },
  }
  return steps[event.key]
}

/** Whether `a` and `b` are the same region. */
export function same(a: Box | undefined, b: Box | undefined): boolean {
  if (a === undefined || b === undefined) return a === b
  return a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height
}
