// The live view's drawing chosen (P4.05a′): WebGL2 where the browser gives it, with its options,
// and the 2D canvas where it refuses.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { bitmap } from '../../../test/preview'
import { fakeGl } from '../../../test/webgl'
import { renderer } from './renderer'
import { OPTIONS } from './webgl'

afterEach(() => {
  vi.restoreAllMocks()
})

/** A canvas whose contexts are `given`, by kind, and the kinds it was asked for. */
function canvasGiving(given: Record<string, unknown>) {
  const canvas = document.createElement('canvas')
  const asked: unknown[][] = []
  vi.spyOn(canvas, 'getContext').mockImplementation(((...args: unknown[]) => {
    asked.push(args)
    return given[args[0] as string] ?? null
  }) as never)
  return { canvas, asked }
}

describe('the drawing chosen', () => {
  it('is WebGL2 where the browser gives it, without depth, stencil or antialiasing', () => {
    const fake = fakeGl()
    const { canvas, asked } = canvasGiving({ webgl2: fake.gl })
    const drawer = renderer(canvas, () => undefined)
    expect(drawer.kind).toBe('webgl2')
    expect(asked).toEqual([['webgl2', { antialias: false, depth: false, stencil: false }]])
    expect(OPTIONS).toEqual({ antialias: false, depth: false, stencil: false })
    drawer.draw(bitmap())
    expect(fake.called('drawArrays')).toHaveLength(1)
  })

  it('is the 2D canvas where WebGL2 is refused, drawing the frame fitted', () => {
    const drawn: unknown[][] = []
    const context = {
      canvas: Object.assign(document.createElement('canvas'), { width: 912, height: 304 }),
      clearRect: () => undefined,
      drawImage: (...args: unknown[]) => drawn.push(args.slice(1)),
      imageSmoothingQuality: 'low',
    }
    const { canvas, asked } = canvasGiving({ '2d': context })
    const drawer = renderer(canvas, () => undefined)
    expect(drawer.kind).toBe('2d')
    expect(asked.map(([kind]) => kind)).toEqual(['webgl2', '2d'])
    drawer.draw(bitmap())
    expect(drawn).toEqual([[228, 0, 456, 304]])
    drawer.dispose()
  })

  it('draws nothing, and throws nothing, on a canvas that gives neither', () => {
    const { canvas } = canvasGiving({})
    const drawer = renderer(canvas, () => undefined)
    expect(drawer.kind).toBe('2d')
    expect(() => drawer.draw(bitmap())).not.toThrow()
  })
})
