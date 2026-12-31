// The scan's form (P4.07a): where it starts, and what it asks the plan with.
import { describe, expect, it } from 'vitest'
import { STAGE } from '../../../test/stage'
import type { Capabilities } from '../../api/stage'
import { fresh, isPlaced, KINDS, place, request } from './form'

const caps = STAGE as Capabilities
/** A form placed where the stage starts. */
const placed = (at = { x: 2_000, y: 1_500, z: 1_002 }) => {
  const form = fresh()
  place(form, at, caps)
  return form
}

describe("the scan's form", () => {
  it('starts where the stage is, to the places shown: one tile, and a z range about it', () => {
    const form = fresh()
    expect(isPlaced(form)).toBe(false)
    place(form, { x: 2_000.0625, y: 1_500.3125, z: 1_002.04 }, caps)
    expect(isPlaced(form)).toBe(true)
    expect(form.area).toEqual({ x0: 2_000.1, y0: 1_500.3, x1: 2_000.1, y1: 1_500.3 })
    expect(form.range).toEqual({ from: 992, to: 1_012, step: 1 })
  })

  it("holds the z range to the travel, at either end, or to nothing where there's no z", () => {
    expect(placed({ x: 0, y: 0, z: 4 }).range).toMatchObject({ from: 0, to: 14 })
    expect(placed({ x: 0, y: 0, z: 9_995 }).range).toMatchObject({ from: 9_985, to: 10_000 })
    const flat = { ...caps, axes: caps.axes.filter((a) => a.axis !== 'z') }
    const form = fresh()
    place(form, { x: 0, y: 0, z: 0 }, flat)
    expect(form.range).toMatchObject({ from: -10, to: 10 })
  })

  it('is placed once: what was typed stays as the stage moves', () => {
    const form = placed()
    form.area.x1 = 2_500
    place(form, { x: 9, y: 9, z: 9 }, caps)
    expect(form.area).toEqual({ x0: 2_000, y0: 1_500, x1: 2_500, y1: 1_500 })
    expect(form.range.from).toBe(992)
  })

  it('asks for an area with its overlap as a fraction, and when it autofocuses', () => {
    const form = placed()
    form.overlap = 15
    expect(request(form)).toEqual({
      pattern: { kind: 'snake', x0: 2_000, y0: 1_500, x1: 2_000, y1: 1_500, overlap: 0.15 },
      autofocus: { at: 'never' },
      settle_ms: 50,
    })
    form.autofocus = 'first'
    expect(request(form).autofocus).toEqual({ at: 'first' })
    form.autofocus = 'every'
    form.every = 4
    expect(request(form).autofocus).toEqual({ at: 'every', tiles: 4 })
  })

  it('asks for a z range, or planes, without an autofocus, which the server takes for an area only', () => {
    const form = placed()
    form.autofocus = 'first'
    form.settle = 120
    form.kind = 'z_range'
    expect(request(form)).toEqual({
      pattern: { kind: 'z_range', from: 992, to: 1_012, step: 1 },
      settle_ms: 120,
    })
    form.kind = 'z_around'
    form.around = { planes: 7, step: 0.5 }
    expect(request(form)).toEqual({
      pattern: { kind: 'z_around', planes: 7, step: 0.5 },
      settle_ms: 120,
    })
  })

  it("names an exposure only when it is the scan's own", () => {
    const form = placed()
    form.exposureMs = 25
    for (const kind of ['snake', 'z_range', 'z_around'] as const) {
      form.kind = kind
      form.exposure = 'live'
      expect(request(form), kind).not.toHaveProperty('exposure_ms')
      form.exposure = 'own'
      expect(request(form), kind).toHaveProperty('exposure_ms', 25)
    }
  })

  it('asks for its tiles straightened, whatever the pattern, only when they are to be', () => {
    const form = placed()
    for (const kind of KINDS) {
      form.kind = kind
      form.straighten = false
      expect(request(form), kind).not.toHaveProperty('straighten')
      form.straighten = true
      expect(request(form), kind).toHaveProperty('straighten', true)
    }
  })
})
