// A frame drawn with WebGL2 (P4.05a′, ADR-0040): one textured quad, fitted whole to the view
// through its viewport, the rest cleared. A lost context is made again when the browser gives it
// back, and the frame shown drawn again.
import { fit } from './canvas'

const VERTEX = `#version 300 es
in vec2 corner;
out vec2 at;
void main() {
  // The image's first row is its top, and the texture's first row is drawn at the bottom.
  at = vec2(corner.x, 1.0 - corner.y);
  gl_Position = vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}`

const FRAGMENT = `#version 300 es
precision mediump float;
uniform sampler2D frame;
in vec2 at;
out vec4 colour;
void main() {
  colour = texture(frame, at);
}`

/** The context's options: no depth, stencil or antialiasing, which one quad doesn't need. */
export const OPTIONS: WebGLContextAttributes = { antialias: false, depth: false, stencil: false }

/** What it holds on the GPU while its context lasts. The quad's corners are read through the
 * context's own vertex array, as nothing else is drawn. */
interface Held {
  program: WebGLProgram
  quad: WebGLBuffer
  texture: WebGLTexture
}

function compile(gl: WebGL2RenderingContext, kind: GLenum, source: string): WebGLShader {
  const shader = gl.createShader(kind)!
  gl.shaderSource(shader, source)
  gl.compileShader(shader)
  if (gl.getShaderParameter(shader, gl.COMPILE_STATUS) !== true)
    throw new Error(`a shader didn't compile: ${gl.getShaderInfoLog(shader)}`)
  return shader
}

/** Draws frames on `gl`'s canvas; `restored` is called once a lost context is made again. */
export class WebGlRenderer {
  readonly kind = 'webgl2'
  readonly #gl: WebGL2RenderingContext
  readonly #restored: () => void
  #held: Held | undefined

  constructor(gl: WebGL2RenderingContext, restored: () => void) {
    this.#gl = gl
    this.#restored = restored
    gl.canvas.addEventListener('webglcontextlost', this.#lost)
    gl.canvas.addEventListener('webglcontextrestored', this.#back)
    if (!gl.isContextLost()) this.#held = this.#make()
  }

  /** Draws `image` fitted to the canvas, the rest cleared; nothing while the context is lost. */
  draw(image: ImageBitmap): void {
    const gl = this.#gl
    if (this.#held === undefined) return
    const { width, height } = gl.canvas
    gl.viewport(0, 0, width, height)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
    // Centred, so as far from the bottom, where the viewport starts, as from the top.
    const at = fit(image.width, image.height, width, height)
    gl.viewport(Math.round(at.x), Math.round(at.y), Math.round(at.width), Math.round(at.height))
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
  }

  /** Lets go of what it holds, and of the canvas's events. */
  dispose(): void {
    const gl = this.#gl
    gl.canvas.removeEventListener('webglcontextlost', this.#lost)
    gl.canvas.removeEventListener('webglcontextrestored', this.#back)
    const held = this.#held
    this.#held = undefined
    if (held === undefined) return
    gl.deleteTexture(held.texture)
    gl.deleteBuffer(held.quad)
    gl.deleteProgram(held.program)
  }

  /** The program, the quad's four corners, and the texture, made in a context. */
  #make(): Held {
    const gl = this.#gl
    const vertex = compile(gl, gl.VERTEX_SHADER, VERTEX)
    const fragment = compile(gl, gl.FRAGMENT_SHADER, FRAGMENT)
    const program = gl.createProgram()
    gl.attachShader(program, vertex)
    gl.attachShader(program, fragment)
    gl.linkProgram(program)
    gl.deleteShader(vertex)
    gl.deleteShader(fragment)
    if (gl.getProgramParameter(program, gl.LINK_STATUS) !== true)
      throw new Error(`the program didn't link: ${gl.getProgramInfoLog(program)}`)
    gl.useProgram(program)
    const quad = gl.createBuffer()
    gl.bindBuffer(gl.ARRAY_BUFFER, quad)
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW)
    const corner = gl.getAttribLocation(program, 'corner')
    gl.enableVertexAttribArray(corner)
    gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0)
    const texture = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
    gl.clearColor(0, 0, 0, 0)
    return { program, quad, texture }
  }

  /** The context is lost: what it held is gone. Without `preventDefault` it isn't given back. */
  readonly #lost = (event: Event) => {
    event.preventDefault()
    this.#held = undefined
  }

  /** The context is back, empty: everything is made again, and the frame shown drawn again. */
  readonly #back = () => {
    this.#held = this.#make()
    this.#restored()
  }
}
