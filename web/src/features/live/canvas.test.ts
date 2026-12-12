// A frame on the 2D canvas (P4.05a): drawn where the view places it (P4.05b), the rest cleared;
// smoothed, or its pixels drawn as squares past one to one.
import { describe, expect, it } from 'vitest'
import { bitmap } from '../../../test/preview'
import { drawPlaced, fit, type Context2D } from './canvas'

/** A 2D context by hand, `width` × `height`, keeping its calls. */
function context2d(width: number, height: number) {
  const calls: unknown[][] = []
  const context = {
    canvas: { width, height },
    clearRect: (...args: unknown[]) => calls.push(['clear', ...args]),
    drawImage: (...args: unknown[]) => calls.push(['draw', ...args.slice(1)]),
    imageSmoothingEnabled: true,
    imageSmoothingQuality: 'low',
  } as unknown as Context2D
  return { context, calls }
}

describe('a frame on the 2D canvas', () => {
  it('is fitted whole to the view, its shape kept, and centred', () => {
    expect(fit(400, 300, 800, 300)).toEqual({ x: 200, y: 0, width: 400, height: 300 })
    expect(fit(400, 300, 400, 600)).toEqual({ x: 0, y: 150, width: 400, height: 300 })
    expect(fit(100, 100, 300, 300)).toEqual({ x: 0, y: 0, width: 300, height: 300 })
  })

  it('is drawn where it is placed, the part of it placed, the rest of the view cleared first', () => {
    const { context, calls } = context2d(800, 300)
    drawPlaced(context, bitmap(400, 300), {
      source: { x: 100, y: 50, width: 200, height: 150 },
      target: { x: 200, y: 0, width: 400, height: 300 },
      smooth: true,
    })
    expect(calls).toEqual([
      ['clear', 0, 0, 800, 300],
      ['draw', 100, 50, 200, 150, 200, 0, 400, 300],
    ])
    expect([context.imageSmoothingEnabled, context.imageSmoothingQuality]).toEqual([true, 'high'])
  })

  it('draws its pixels as squares when asked, and only clears when none of it shows', () => {
    const { context, calls } = context2d(800, 300)
    const placed = {
      source: { x: 0, y: 0, width: 100, height: 75 },
      target: { x: 0, y: 0, width: 400, height: 300 },
      smooth: false,
    }
    drawPlaced(context, bitmap(400, 300), placed)
    expect(context.imageSmoothingEnabled).toBe(false)
    calls.length = 0
    drawPlaced(context, bitmap(400, 300), undefined)
    expect(calls).toEqual([['clear', 0, 0, 800, 300]])
  })
})
