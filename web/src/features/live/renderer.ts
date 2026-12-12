// The live view's drawing (P4.05a′, ADR-0040): WebGL2 where the browser gives it, and the 2D
// canvas where it refuses.
import { drawPlaced } from './canvas'
import type { Placing } from './view'
import { OPTIONS, WebGlRenderer } from './webgl'

/** What draws the frames on a canvas. */
export interface Renderer {
  /** WebGL2, or the 2D canvas. */
  readonly kind: 'webgl2' | '2d'
  /** Draws `image` as `placed`, the rest cleared; only clears when none of it shows. */
  draw(image: ImageBitmap, placed: Placing | undefined): void
  /** Lets go of what it holds. */
  dispose(): void
}

/** A renderer for `canvas`: WebGL2, or the 2D canvas where it is refused. `restored` is called
 * once a lost WebGL2 context is made again, for the frame shown to be drawn again. */
export function renderer(canvas: HTMLCanvasElement, restored: () => void): Renderer {
  const gl = canvas.getContext('webgl2', OPTIONS)
  if (gl !== null) return new WebGlRenderer(gl, restored)
  const context = canvas.getContext('2d')
  return {
    kind: '2d',
    draw: (image, placed) => {
      if (context !== null) drawPlaced(context, image, placed)
    },
    dispose: () => undefined,
  }
}
