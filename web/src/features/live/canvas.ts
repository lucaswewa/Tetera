// A frame on the live view's 2D canvas (P4.05a), WebGL2's fallback (P4.05a′): drawn where the
// view places it (P4.05b), smoothed, or its pixels drawn as squares past one to one.
import type { Placing } from './view'

/** Where a `width` × `height` image goes in a `viewWidth` × `viewHeight` view: fitted, centred. */
export function fit(width: number, height: number, viewWidth: number, viewHeight: number) {
  const scale = Math.min(viewWidth / width, viewHeight / height)
  const w = width * scale
  const h = height * scale
  return { x: (viewWidth - w) / 2, y: (viewHeight - h) / 2, width: w, height: h }
}

/** The part of a 2D context the view uses. */
export type Context2D = Pick<
  CanvasRenderingContext2D,
  'canvas' | 'clearRect' | 'drawImage' | 'imageSmoothingEnabled' | 'imageSmoothingQuality'
>

/** Draws `image` on `context`'s canvas as `placed`, the rest cleared; only cleared when none of
 * it shows. */
export function drawPlaced(
  context: Context2D,
  image: ImageBitmap,
  placed: Placing | undefined,
): void {
  const { width, height } = context.canvas
  context.clearRect(0, 0, width, height)
  if (placed === undefined) return
  const { source: s, target: t } = placed
  context.imageSmoothingEnabled = placed.smooth
  context.imageSmoothingQuality = 'high'
  context.drawImage(image, s.x, s.y, s.width, s.height, t.x, t.y, t.width, t.height)
}
