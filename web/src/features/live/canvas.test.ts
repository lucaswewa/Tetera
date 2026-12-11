// A frame on the 2D canvas (P4.05a): fitted whole, its shape kept, centred, the rest cleared.
import { describe, expect, it } from 'vitest'
import { bitmap } from '../../../test/preview'
import { drawFitted, fit, type Context2D } from './canvas'

describe('a frame on the 2D canvas', () => {
  it('is fitted whole to the view, its shape kept, and centred', () => {
    expect(fit(400, 300, 800, 300)).toEqual({ x: 200, y: 0, width: 400, height: 300 })
    expect(fit(400, 300, 400, 600)).toEqual({ x: 0, y: 150, width: 400, height: 300 })
    expect(fit(100, 100, 300, 300)).toEqual({ x: 0, y: 0, width: 300, height: 300 })
  })

  it('is drawn there, the rest of the view cleared first', () => {
    const calls: unknown[][] = []
    const context = {
      canvas: { width: 800, height: 300 },
      clearRect: (...args: unknown[]) => calls.push(['clear', ...args]),
      drawImage: (...args: unknown[]) => calls.push(['draw', ...args.slice(1)]),
      imageSmoothingQuality: 'low',
    } as unknown as Context2D
    drawFitted(context, bitmap(400, 300))
    expect(calls).toEqual([
      ['clear', 0, 0, 800, 300],
      ['draw', 200, 0, 400, 300],
    ])
    expect(context.imageSmoothingQuality).toBe('high')
  })
})
