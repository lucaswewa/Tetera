// The live view's transform (P4.05b): the frame's pixels to the canvas's and back; zoom about a
// point; fit and one to one; pan held to the frame; the region asked for; and where a frame goes.
import { describe, expect, it } from 'vitest'
import { fitScale, fitted, held, MOST, oneToOne, panned, placing, resized, shown } from './view'
import { toDevice, toFrame, zoomed, zoomedAtCentre, type View } from './view'

/** The simulator's small frame, 912 × 608, on a canvas of 800 × 600. */
const FRAME = { width: 912, height: 608 }
const CANVAS = { width: 800, height: 600 }

const near = (a: { x: number; y: number }, b: { x: number; y: number }) => {
  expect(a.x).toBeCloseTo(b.x, 9)
  expect(a.y).toBeCloseTo(b.y, 9)
}

describe("the live view's transform", () => {
  it('fits the whole frame, centred, and takes a point there and back', () => {
    const view = fitted(FRAME, CANVAS)
    expect(view.scale).toBeCloseTo(800 / 912, 12)
    expect([view.centre, view.fitted]).toEqual([{ x: 456, y: 304 }, true])
    // The frame's corner at the canvas's left edge; its middle at the canvas's.
    near(toDevice(view, { x: 0, y: 0 }), { x: 0, y: 300 - 304 * (800 / 912) })
    near(toDevice(view, { x: 456, y: 304 }), { x: 400, y: 300 })
    for (const at of [
      { x: 0, y: 0 },
      { x: 123.5, y: 77.25 },
      { x: 912, y: 608 },
    ])
      near(toFrame(view, toDevice(view, at)), at)
    const close = zoomed(view, 3, { x: 610, y: 120 })
    near(toDevice(close, toFrame(close, { x: 17, y: 590 })), { x: 17, y: 590 })
  })

  it('zooms about a point, which stays over the same point of the frame', () => {
    const view = fitted(FRAME, CANVAS)
    const about = { x: 600, y: 150 }
    const under = toFrame(view, about)
    const close = zoomed(view, 2.5, about)
    expect(close.scale).toBeCloseTo(view.scale * 2.5, 12)
    expect(close.fitted).toBe(false)
    near(toFrame(close, about), under)
    // And about another, further in.
    const closer = zoomed(close, 1.25, { x: 410, y: 333 })
    near(toFrame(closer, { x: 410, y: 333 }), toFrame(close, { x: 410, y: 333 }))
  })

  it('zooms about the middle, from the keys', () => {
    const close = zoomedAtCentre(fitted(FRAME, CANVAS), 2)
    near(close.centre, { x: 456, y: 304 })
    expect(close.scale).toBeCloseTo((2 * 800) / 912, 12)
  })

  it('goes no further out than fitted, nor closer in than 16 device pixels a frame pixel', () => {
    const view = fitted(FRAME, CANVAS)
    expect(zoomed(zoomed(view, 3, { x: 0, y: 0 }), 0.1, { x: 0, y: 0 })).toEqual(view)
    expect(zoomed(view, 0.5, { x: 100, y: 100 })).toEqual(view)
    expect(zoomed(view, 1_000, { x: 400, y: 300 }).scale).toBe(MOST)
    // Off the middle, the closest still keeps its point under the pointer.
    const at = { x: 610, y: 120 }
    const closest = zoomed(view, 1_000, at)
    expect(closest.scale).toBe(MOST)
    near(toFrame(closest, at), toFrame(view, at))
  })

  it('shows one frame pixel a device pixel, about the middle, and fits again', () => {
    const view = zoomed(fitted(FRAME, CANVAS), 3, { x: 200, y: 100 })
    const one = oneToOne(view)
    expect(one.scale).toBeCloseTo(1, 12)
    near(one.centre, held({ ...view, scale: 1 }).centre)
    expect(fitted(one.frame, one.canvas)).toEqual(fitted(FRAME, CANVAS))
    // A frame smaller than the canvas fits larger than one to one; one to one is then fitted.
    const small = fitted({ width: 200, height: 100 }, CANVAS)
    expect(small.scale).toBe(4)
    expect(oneToOne(small)).toEqual(small)
  })

  it('pans by device pixels, held to the frame; not at all while fitted', () => {
    const view = zoomedAtCentre(fitted(FRAME, CANVAS), 4)
    const moved = panned(view, 80, -40)
    near(moved.centre, { x: 456 - 80 / view.scale, y: 304 + 40 / view.scale })
    // Its edge at the canvas's edge, no further.
    const far = panned(view, 100_000, 100_000)
    near(toDevice(far, { x: 0, y: 0 }), { x: 0, y: 0 })
    const other = panned(view, -100_000, -100_000)
    near(toDevice(other, { x: 912, y: 608 }), { x: 800, y: 600 })
    const whole = fitted(FRAME, CANVAS)
    expect(panned(whole, 50, 50)).toBe(whole)
  })

  it('keeps centred an axis the canvas shows whole', () => {
    // Zoomed a little: the frame's width overfills the canvas, its height doesn't.
    const view = zoomedAtCentre(fitted(FRAME, CANVAS), 1.1)
    expect(FRAME.height * view.scale).toBeLessThan(600)
    const moved = panned(view, 30, 200)
    expect(moved.centre.y).toBe(304)
    expect(moved.centre.x).toBeCloseTo(456 - 30 / view.scale, 9)
  })

  it('fits again on a new canvas when it was fitted; else holds its scale and point', () => {
    const view = fitted(FRAME, CANVAS)
    const wider = { width: 1200, height: 600 }
    expect(resized(view, wider)).toEqual(fitted(FRAME, wider))
    expect(resized(view, { width: 400, height: 300 })).toEqual(
      fitted(FRAME, { width: 400, height: 300 }),
    )
    expect(resized(view, CANVAS)).toBe(view)
    const close = zoomed(view, 4, { x: 300, y: 300 })
    const now = resized(close, wider)
    expect([now.scale, now.fitted, now.canvas]).toEqual([close.scale, false, wider])
    near(now.centre, held({ ...close, canvas: wider }).centre)
    // Panned to the frame's right edge, then wider: held there, not past it.
    const right = panned(close, -10_000, 0)
    expect(toDevice(right, { x: 912, y: 0 }).x).toBeCloseTo(800, 9)
    expect(toDevice(resized(right, wider), { x: 912, y: 0 }).x).toBeCloseTo(1200, 9)
  })

  it('asks for the region shown, in whole pixels within the frame; nothing when it is all', () => {
    const view = fitted(FRAME, CANVAS)
    expect(shown(view)).toBeUndefined()
    // One to one about the middle: 800 × 600 of the frame, from (56, 4).
    expect(shown(oneToOne(view))).toEqual({ x: 56, y: 4, width: 800, height: 600 })
    // A fractional edge is taken whole, outwards.
    const at: View = {
      frame: FRAME,
      canvas: CANVAS,
      scale: 2,
      centre: { x: 300.3, y: 200.6 },
      fitted: false,
    }
    expect(shown(at)).toEqual({ x: 100, y: 50, width: 401, height: 301 })
    // Only the width overfilled: the whole height.
    const wide = zoomedAtCentre(view, 1.1)
    expect(shown(wide)).toMatchObject({ y: 0, height: 608 })
  })

  it('asks for 16 pixels each way at the least, within the frame', () => {
    const close: View = { ...fitted(FRAME, CANVAS), scale: MOST, fitted: false }
    // 800 / 16 is 50 wide; a narrow canvas shows fewer than 16.
    const narrow = { ...close, canvas: { width: 100, height: 600 }, centre: { x: 2, y: 300 } }
    expect(shown(narrow)).toMatchObject({ x: 0, width: 16 })
    const right = { ...narrow, centre: { x: 911, y: 300 } }
    expect(shown(right)).toMatchObject({ x: 896, width: 16 })
  })

  it('places a frame by the region it shows: the part on the canvas, and where', () => {
    const view: View = {
      frame: FRAME,
      canvas: CANVAS,
      scale: 2,
      centre: { x: 300, y: 200 },
      fitted: false,
    }
    // The region shown exactly, its image at its native size: all of it, over all the canvas.
    expect(
      placing(view, { width: 400, height: 300 }, { x: 100, y: 50, width: 400, height: 300 }),
    ).toEqual({
      source: { x: 0, y: 0, width: 400, height: 300 },
      target: { x: 0, y: 0, width: 800, height: 600 },
      smooth: false,
    })
    // An earlier frame, of the whole frame at a quarter of its size: only its part on the canvas.
    expect(
      placing(view, { width: 228, height: 152 }, { x: 0, y: 0, width: 912, height: 608 }),
    ).toEqual({
      source: { x: 25, y: 12.5, width: 100, height: 75 },
      target: { x: 0, y: 0, width: 800, height: 600 },
      smooth: false,
    })
    // A region off the canvas: nothing to draw.
    expect(
      placing(view, { width: 50, height: 50 }, { x: 800, y: 500, width: 50, height: 50 }),
    ).toBeUndefined()
  })

  it('places in whole device pixels, its part to match; smoothed up to one to one', () => {
    const view = fitted(FRAME, CANVAS)
    const at = placing(view, { width: 800, height: 533 }, { x: 0, y: 0, width: 912, height: 608 })!
    // 608 × 800 / 912 rows from 33⅓: each edge rounded, 33 to 567.
    expect(at.target).toEqual({ x: 0, y: 33, width: 800, height: 534 })
    expect(at.smooth).toBe(true)
    expect(at.source.width).toBeCloseTo(800, 9)
    // The part to match, exactly: a third of a row past the image's edge, which its edge fills.
    expect(at.source.y).toBeCloseTo(-1 / 3, 3)
    expect(at.source.y + at.source.height).toBeCloseTo(533 + 1 / 3, 3)
    expect(fitScale(FRAME, CANVAS)).toBe(view.scale)
  })
})
