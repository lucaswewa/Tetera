// A frame on the live view's 2D canvas (P4.05a): fitted whole to the view, its shape kept, and
// centred. WebGL2 comes with P4.05a′, this as its fallback.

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
  'canvas' | 'clearRect' | 'drawImage' | 'imageSmoothingQuality'
>

/** Draws `image` on `context`'s canvas, fitted; the rest cleared. */
export function drawFitted(context: Context2D, image: ImageBitmap): void {
  const { width, height } = context.canvas
  const at = fit(image.width, image.height, width, height)
  context.clearRect(0, 0, width, height)
  context.imageSmoothingQuality = 'high'
  context.drawImage(image, at.x, at.y, at.width, at.height)
}
