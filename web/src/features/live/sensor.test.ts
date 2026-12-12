// The live view's ROI made the camera's (P4.06a′): examples, then its properties over many
// cases drawn from a seeded generator, across binnings, steps, sensors and the ROI already set.
import { describe, expect, it } from 'vitest'
import { sensorRegion, type Readout, type Region } from './sensor'

/** The virtual camera's binned 2 × 2 mode, read out whole. */
const WHOLE: Readout = {
  sensor: { width: 2736, height: 1824 },
  roi: null,
  binning: { x: 1, y: 1 },
  step: [2, 2],
}

/** Numbers from 0 to 1, the same each run: mulberry32, from `seed`. */
function numbers(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4_294_967_296
  }
}

/** A case: a camera reading out some region of its sensor, binned, on its step; and a region
 * of the frame it gives. */
function cases(count: number, seed = 7): { now: Readout; region: Region }[] {
  const next = numbers(seed)
  const int = (low: number, high: number) => low + Math.floor(next() * (high - low + 1))
  return Array.from({ length: count }, () => {
    const step: [number, number] = [[1, 2, 4, 8][int(0, 3)]!, [1, 2, 4][int(0, 2)]!]
    // Across and down apart, so neither is taken for the other.
    const binning = { x: [1, 2, 3][int(0, 2)]!, y: [1, 2, 3][int(0, 2)]! }
    const sensor = { width: int(64, 6000), height: int(48, 4000) }
    const most = (side: number, s: number) => Math.floor(side / s) * s
    // The ROI set now, on the step, at least four binned pixels each way; or none.
    let roi: Region | null = null
    if (next() < 0.6) {
      const width = Math.max(
        step[0] * Math.ceil((4 * binning.x) / step[0]),
        most(int(0, sensor.width), step[0]),
      )
      const height = Math.max(
        step[1] * Math.ceil((4 * binning.y) / step[1]),
        most(int(0, sensor.height), step[1]),
      )
      const x = most(int(0, most(sensor.width, step[0]) - width), step[0])
      const y = most(int(0, most(sensor.height, step[1]) - height), step[1])
      roi = { x, y, width, height }
    }
    const frame = roi ?? { x: 0, y: 0, ...sensor }
    const [fw, fh] = [Math.floor(frame.width / binning.x), Math.floor(frame.height / binning.y)]
    const rx = int(0, fw - 1)
    const ry = int(0, fh - 1)
    const region = { x: rx, y: ry, width: int(1, fw - rx), height: int(1, fh - ry) }
    return { now: { sensor, roi, binning, step }, region }
  })
}

describe('the frame’s region made the sensor’s', () => {
  it('is the region itself for the whole sensor unbinned, on the step', () => {
    expect(sensorRegion({ x: 100, y: 50, width: 400, height: 300 }, WHOLE)).toEqual({
      x: 100,
      y: 50,
      width: 400,
      height: 300,
    })
  })

  it('is widened outward to the step', () => {
    expect(sensorRegion({ x: 101, y: 51, width: 400, height: 299 }, WHOLE)).toEqual({
      x: 100,
      y: 50,
      width: 402,
      height: 300,
    })
  })

  it('is offset by the ROI set now, and unbinned', () => {
    const now = { ...WHOLE, roi: { x: 1000, y: 600, width: 800, height: 400 } }
    expect(sensorRegion({ x: 10, y: 20, width: 100, height: 50 }, now)).toEqual({
      x: 1010,
      y: 620,
      width: 100,
      height: 50,
    })
    const binned = { ...now, binning: { x: 2, y: 3 } }
    expect(sensorRegion({ x: 10, y: 20, width: 100, height: 50 }, binned)).toEqual({
      x: 1020,
      y: 660,
      width: 200,
      height: 150,
    })
  })

  it('is held inside the sensor, a step long at least', () => {
    const odd = { ...WHOLE, sensor: { width: 101, height: 75 }, step: [4, 2] as const }
    expect(sensorRegion({ x: 99, y: 74, width: 2, height: 1 }, odd)).toEqual({
      x: 96,
      y: 72,
      width: 4,
      height: 2,
    })
  })

  const many = cases(2_000)

  it('is on the step and inside the sensor', () => {
    for (const { now, region } of many) {
      const got = sensorRegion(region, now)
      const [sx, sy] = now.step
      const where = JSON.stringify({ now, region, got })
      expect(got.x % sx, where).toBe(0)
      expect(got.y % sy, where).toBe(0)
      expect(got.width % sx, where).toBe(0)
      expect(got.height % sy, where).toBe(0)
      expect(got.width, where).toBeGreaterThanOrEqual(sx)
      expect(got.height, where).toBeGreaterThanOrEqual(sy)
      expect(got.x, where).toBeGreaterThanOrEqual(0)
      expect(got.y, where).toBeGreaterThanOrEqual(0)
      expect(got.x + got.width, where).toBeLessThanOrEqual(now.sensor.width)
      expect(got.y + got.height, where).toBeLessThanOrEqual(now.sensor.height)
    }
  })

  it('holds the sensor’s pixels under the region, and less than a step more each side', () => {
    for (const { now, region } of many) {
      const got = sensorRegion(region, now)
      const at = now.roi ?? { x: 0, y: 0, ...now.sensor }
      const [sx, sy] = now.step
      const left = at.x + region.x * now.binning.x
      const top = at.y + region.y * now.binning.y
      const right = left + region.width * now.binning.x
      const bottom = top + region.height * now.binning.y
      const where = JSON.stringify({ now, region, got })
      // Under it, as far as the step reaches into the sensor.
      const most = (side: number, s: number) => Math.floor(side / s) * s
      expect(got.x, where).toBeLessThanOrEqual(left)
      expect(got.y, where).toBeLessThanOrEqual(top)
      expect(got.x + got.width, where).toBeGreaterThanOrEqual(
        Math.min(right, most(now.sensor.width, sx)),
      )
      expect(got.y + got.height, where).toBeGreaterThanOrEqual(
        Math.min(bottom, most(now.sensor.height, sy)),
      )
      // No more than the step needs.
      expect(got.x, where).toBeGreaterThan(Math.min(left, most(now.sensor.width, sx) - sx) - sx)
      expect(got.y, where).toBeGreaterThan(Math.min(top, most(now.sensor.height, sy) - sy) - sy)
      expect(got.x + got.width, where).toBeLessThan(Math.max(right, got.x + sx) + sx)
      expect(got.y + got.height, where).toBeLessThan(Math.max(bottom, got.y + sy) + sy)
    }
  })

  it('is the same region however many crops it is reached through', () => {
    // A crop inside a crop is the region of the whole frame it shows.
    for (const { now, region } of many) {
      if (now.roi === null) continue
      const got = sensorRegion(region, now)
      const whole = {
        x: (now.roi.x + region.x * now.binning.x) / now.binning.x,
        y: (now.roi.y + region.y * now.binning.y) / now.binning.y,
        width: region.width,
        height: region.height,
      }
      const where = JSON.stringify({ now, region, got })
      expect(sensorRegion(whole, { ...now, roi: null }), where).toEqual(got)
    }
  })

  it('is the camera’s ROI again for the whole frame it gives', () => {
    for (const { now } of many) {
      if (now.roi === null) continue
      const frame = {
        x: 0,
        y: 0,
        width: now.roi.width / now.binning.x,
        height: now.roi.height / now.binning.y,
      }
      expect(sensorRegion(frame, now), JSON.stringify(now)).toEqual(now.roi)
    }
  })
})
