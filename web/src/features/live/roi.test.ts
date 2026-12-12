// The ROI's maths (P4.05b′): placed in the middle of what is shown, drawn between two points,
// moved and stretched in whole pixels, and held inside the frame at 2 × 2 at least; the arrows'
// steps; and two regions compared.
import { describe, expect, it } from 'vitest'
import {
  CORNERS,
  LEAST,
  moved,
  placed,
  same,
  spanned,
  stepOf,
  stretched,
  within,
  type Corner,
} from './roi'
import { fitted, zoomed, type Box } from './view'

const frame = { width: 912, height: 608 }
const roi: Box = { x: 100, y: 50, width: 40, height: 30 }

describe('the ROI', () => {
  it('is held inside the frame in whole pixels, at 2 × 2 at least, moved rather than cut', () => {
    expect(within({ x: 10.4, y: 20.6, width: 30.5, height: 9.4 }, frame)).toEqual({
      x: 10,
      y: 21,
      width: 31,
      height: 9,
    })
    expect(within({ x: 900, y: 600, width: 40, height: 30 }, frame)).toEqual({
      x: 872,
      y: 578,
      width: 40,
      height: 30,
    })
    expect(within({ x: -5, y: -1, width: 0, height: 1 }, frame)).toEqual({
      x: 0,
      y: 0,
      width: LEAST,
      height: LEAST,
    })
    expect(within({ x: 3, y: 3, width: 2_000, height: 900 }, frame)).toEqual({
      x: 0,
      y: 0,
      ...frame,
    })
  })

  it('is placed in the middle of what is shown, half of it each way', () => {
    const whole = fitted(frame, { width: 456, height: 304 })
    expect(placed(whole)).toEqual({ x: 228, y: 152, width: 456, height: 304 })
    // Twice as close about the canvas's top-left corner: the frame's top-left quarter shown.
    const corner = zoomed(fitted(frame, { width: 912, height: 608 }), 2, { x: 0, y: 0 })
    expect(placed(corner)).toEqual({ x: 114, y: 76, width: 228, height: 152 })
  })

  it('is drawn between two points either way round, to each pixel they reach into', () => {
    const drawn = { x: 10, y: 20, width: 21, height: 11 }
    expect(spanned({ x: 10.5, y: 20.2 }, { x: 30.1, y: 30.9 }, frame)).toEqual(drawn)
    expect(spanned({ x: 30.1, y: 30.9 }, { x: 10.5, y: 20.2 }, frame)).toEqual(drawn)
    // Past the frame's edges, to them; a click, 2 × 2.
    expect(spanned({ x: -40, y: 590 }, { x: 5, y: 700 }, frame)).toEqual({
      x: 0,
      y: 590,
      width: 5,
      height: 18,
    })
    expect(spanned({ x: 7.5, y: 7.5 }, { x: 7.5, y: 7.5 }, frame)).toEqual({
      x: 7,
      y: 7,
      width: LEAST,
      height: LEAST,
    })
    expect(spanned({ x: 950, y: 9 }, { x: 990, y: 9.5 }, frame)).toEqual({
      x: 910,
      y: 9,
      width: LEAST,
      height: LEAST,
    })
  })

  it('moves by whole pixels, its size kept, and stops at the frame', () => {
    expect(moved(roi, 3.4, -2.6, frame)).toEqual({ ...roi, x: 103, y: 47 })
    expect(moved(roi, -500, 1_000, frame)).toEqual({ ...roi, x: 0, y: 578 })
    expect(moved(roi, 2_000, -60, frame)).toEqual({ ...roi, x: 872, y: 0 })
  })

  it('stretches by a corner, the opposite one staying, no smaller than 2 × 2 nor past the frame', () => {
    const by = (corner: Corner, dx: number, dy: number) => stretched(roi, corner, dx, dy, frame)
    expect(by('top-left', -10.4, 5.6)).toEqual({ x: 90, y: 56, width: 50, height: 24 })
    expect(by('top-right', 10, -5)).toEqual({ x: 100, y: 45, width: 50, height: 35 })
    expect(by('bottom-left', 5, 5)).toEqual({ x: 105, y: 50, width: 35, height: 35 })
    expect(by('bottom-right', -5, 10)).toEqual({ x: 100, y: 50, width: 35, height: 40 })
    // Past the opposite corner: 2 × 2 against it. Past the frame: to its edge.
    expect(by('top-left', 100, 100)).toEqual({ x: 138, y: 78, width: 2, height: 2 })
    expect(by('bottom-right', -100, -100)).toEqual({ x: 100, y: 50, width: 2, height: 2 })
    expect(by('top-left', -500, -500)).toEqual({ x: 0, y: 0, width: 140, height: 80 })
    expect(by('bottom-right', 2_000, 2_000)).toEqual({ x: 100, y: 50, width: 812, height: 558 })
    expect(CORNERS).toEqual(['top-left', 'top-right', 'bottom-left', 'bottom-right'])
  })

  it('takes a step from each arrow, ten with Shift, and none from another key', () => {
    expect(stepOf({ key: 'ArrowLeft', shiftKey: false })).toEqual({ x: -1, y: 0 })
    expect(stepOf({ key: 'ArrowRight', shiftKey: true })).toEqual({ x: 10, y: 0 })
    expect(stepOf({ key: 'ArrowUp', shiftKey: false })).toEqual({ x: 0, y: -1 })
    expect(stepOf({ key: 'ArrowDown', shiftKey: true })).toEqual({ x: 0, y: 10 })
    for (const key of ['Enter', ' ', '+', 'Home', 'a']) {
      expect(stepOf({ key, shiftKey: false }), key).toBeUndefined()
    }
  })

  it('is the same as another only when all four agree', () => {
    expect(same(roi, { ...roi })).toBe(true)
    for (const other of [{ x: 101 }, { y: 51 }, { width: 41 }, { height: 31 }]) {
      expect(same(roi, { ...roi, ...other }), JSON.stringify(other)).toBe(false)
    }
    expect(same(undefined, undefined)).toBe(true)
    expect(same(roi, undefined)).toBe(false)
    expect(same(undefined, roi)).toBe(false)
  })
})
