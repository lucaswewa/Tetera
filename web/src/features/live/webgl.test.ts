// The frame drawn with WebGL2 (P4.05a′), against a context by hand: one program, a quad and a
// texture made as it starts; each frame uploaded and fitted by the viewport; a lost context
// made again; and all let go.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { bitmap } from '../../../test/preview'
import { fakeGl } from '../../../test/webgl'
import { WebGlRenderer } from './webgl'

/** A renderer on a canvas `width` × `height`, over a context by hand. */
function drawing(width = 800, height = 600) {
  const fake = fakeGl()
  fake.canvas.width = width
  fake.canvas.height = height
  const restored = vi.fn()
  const renderer = new WebGlRenderer(fake.gl, restored)
  return { ...fake, renderer, restored }
}

afterEach(() => {
  vi.restoreAllMocks()
})

describe('the frame drawn with WebGL2', () => {
  it('makes one program of two shaders, the quad of four corners, and the texture', () => {
    const { names, called } = drawing()
    expect(called('createShader')).toEqual([['VERTEX_SHADER'], ['FRAGMENT_SHADER']])
    expect(names().filter((n) => /shader|program/i.test(n))).toEqual([
      ...['createShader', 'shaderSource', 'compileShader', 'getShaderParameter'],
      ...['createShader', 'shaderSource', 'compileShader', 'getShaderParameter'],
      ...['createProgram', 'attachShader', 'attachShader', 'linkProgram'],
      ...['deleteShader', 'deleteShader', 'getProgramParameter', 'useProgram'],
    ])
    const [[target, corners, usage]] = called('bufferData') as [[string, Float32Array, string]]
    expect([target, [...corners], usage]).toEqual([
      'ARRAY_BUFFER',
      [0, 0, 1, 0, 0, 1, 1, 1],
      'STATIC_DRAW',
    ])
    expect(called('enableVertexAttribArray')).toEqual([[3]])
    expect(called('vertexAttribPointer')).toEqual([[3, 2, 'FLOAT', false, 0, 0]])
    expect(called('texParameteri')).toEqual([
      ['TEXTURE_2D', 'TEXTURE_MIN_FILTER', 'LINEAR'],
      ['TEXTURE_2D', 'TEXTURE_MAG_FILTER', 'LINEAR'],
      ['TEXTURE_2D', 'TEXTURE_WRAP_S', 'CLAMP_TO_EDGE'],
      ['TEXTURE_2D', 'TEXTURE_WRAP_T', 'CLAMP_TO_EDGE'],
    ])
    // Cleared to nothing, so the view's own background shows beside the frame.
    expect(called('clearColor')).toEqual([[0, 0, 0, 0]])
  })

  it('draws a frame: the view cleared, the bitmap uploaded, and the quad fitted by its viewport', () => {
    const { renderer, calls, names, called } = drawing(800, 600)
    const made = calls.length
    const wide = bitmap(400, 100)
    renderer.draw(wide)
    expect(names(made)).toEqual(['viewport', 'clear', 'texImage2D', 'viewport', 'drawArrays'])
    expect(calls.slice(made).map(([, args]) => args)).toEqual([
      [0, 0, 800, 600],
      ['COLOR_BUFFER_BIT'],
      ['TEXTURE_2D', 0, 'RGBA', 'RGBA', 'UNSIGNED_BYTE', wide],
      [0, 200, 800, 200],
      ['TRIANGLE_STRIP', 0, 4],
    ])
    // Tall; and in whole pixels: 300 × 200 in 800 × 600 is 800 × 533⅓, 33⅓ from the bottom.
    renderer.draw(bitmap(100, 400))
    renderer.draw(bitmap(300, 200))
    expect(called('viewport').slice(-3)).toEqual([
      [325, 0, 150, 600],
      [0, 0, 800, 600],
      [0, 33, 800, 533],
    ])
  })

  it("refuses a shader that doesn't compile, or a program that doesn't link, saying why", () => {
    const fake = fakeGl()
    fake.state.compiles = false
    expect(() => new WebGlRenderer(fake.gl, () => undefined)).toThrow(
      "a shader didn't compile: ERROR: 0:3: a fault",
    )
    const other = fakeGl()
    other.state.links = false
    expect(() => new WebGlRenderer(other.gl, () => undefined)).toThrow(
      "the program didn't link: the varyings differ",
    )
  })

  it('draws nothing while its context is lost; makes all again when it is back, and says so', () => {
    const { renderer, lose, restore, called, restored } = drawing()
    expect(lose().defaultPrevented).toBe(true)
    renderer.draw(bitmap())
    expect(called('drawArrays')).toEqual([])
    expect(restored).not.toHaveBeenCalled()
    restore()
    expect(called('createProgram')).toHaveLength(2)
    expect(called('bufferData')).toHaveLength(2)
    expect(called('createTexture')).toHaveLength(2)
    expect(restored).toHaveBeenCalledOnce()
    renderer.draw(bitmap())
    expect(called('drawArrays')).toEqual([['TRIANGLE_STRIP', 0, 4]])
  })

  it('makes nothing on a context lost from the start, until it is back', () => {
    const fake = fakeGl()
    fake.state.lost = true
    const restored = vi.fn()
    const renderer = new WebGlRenderer(fake.gl, restored)
    renderer.draw(bitmap())
    expect(fake.calls).toEqual([['isContextLost', []]])
    fake.restore()
    renderer.draw(bitmap())
    expect(fake.called('createProgram')).toHaveLength(1)
    expect(fake.called('drawArrays')).toHaveLength(1)
    expect(restored).toHaveBeenCalledOnce()
  })

  it("lets go of what it holds, and of the canvas's events", () => {
    const { renderer, calls, called, lose, restore, restored } = drawing()
    const made = calls.filter(([n]) => n.startsWith('create')).length
    renderer.dispose()
    const kinds = (name: string) => called(name).map(([held]) => (held as { kind: string }).kind)
    expect([
      ...kinds('deleteTexture'),
      ...kinds('deleteBuffer'),
      ...kinds('deleteProgram'),
    ]).toEqual(['Texture', 'Buffer', 'Program'])
    // The canvas's events are no longer its: a loss isn't kept, nor anything made again.
    expect(lose().defaultPrevented).toBe(false)
    restore()
    expect(calls.filter(([n]) => n.startsWith('create'))).toHaveLength(made)
    expect(restored).not.toHaveBeenCalled()
    renderer.draw(bitmap())
    expect(called('drawArrays')).toEqual([])
    renderer.dispose()
    expect(called('deleteProgram')).toHaveLength(1)
  })
})
