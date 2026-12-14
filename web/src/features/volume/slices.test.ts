// The slices' model (P4.10c′): a point's plane across each axis at a level, and back; the slices'
// level; their layout, a thin stack's depth stretched; a slice's pixels as its view shows them,
// through a preset; the box's planes; and whether WebGL2 is there.
import { describe, expect, it } from 'vitest'
import { META } from '../../../test/volume'
import type { Triple, VolumeLevel, Voxels } from '../../api/media'
import {
  hasWebgl2,
  layoutOf,
  lookupOf,
  middleOf,
  moved,
  pixelsOf,
  planeOf,
  planesOf,
  sliceLevelFor,
  WHOLE,
} from './slices'

const [finest, middle, coarsest] = META.levels as [VolumeLevel, VolumeLevel, VolumeLevel]

describe('a point, and its planes', () => {
  it('starts at the middle of the finest level', () => {
    expect(middleOf(finest)).toEqual([32, 24, 8])
  })

  it('lies in a plane across each axis, at any level', () => {
    const point: Triple = [32, 24, 8]
    expect(['x', 'y', 'z'].map((axis) => planeOf(point, finest, axis as 'x'))).toEqual([32, 24, 8])
    // Level 2's voxels are 4 × 4 × 2 of the finest's.
    expect(['x', 'y', 'z'].map((axis) => planeOf(point, coarsest, axis as 'x'))).toEqual([8, 6, 4])
    expect(planeOf([3.99, 0, 0], coarsest, 'x')).toBe(0)
    expect(planeOf([4, 0, 0], coarsest, 'x')).toBe(1)
  })

  it('keeps to the volume at its ends', () => {
    expect(planeOf([-1, 0, 0], middle, 'x')).toBe(0)
    expect(planeOf([64, 48, 16], middle, 'x')).toBe(31)
    expect(planeOf([64, 48, 16], middle, 'y')).toBe(23)
    expect(planeOf([64, 48, 16], middle, 'z')).toBe(15)
  })

  it('moves to the middle of a plane along the axes named, the others kept', () => {
    expect(moved([32, 24, 8], coarsest, { x: 3 })).toEqual([14, 24, 8])
    expect(moved([32, 24, 8], coarsest, { y: 0, z: 7 })).toEqual([32, 2, 15])
    expect(moved([32, 24, 8], coarsest, { x: -5, z: 99 })).toEqual([2, 24, 15])
  })

  it('is in the plane it was moved to, at every level, and every plane', () => {
    for (const level of META.levels) {
      for (const [k, axis] of (['x', 'y', 'z'] as const).entries()) {
        for (let plane = 0; plane < level.size[k]!; plane++) {
          expect(planeOf(moved([0, 0, 0], level, { [axis]: plane }), level, axis)).toBe(plane)
        }
      }
    }
  })
})

describe('the slices’ level', () => {
  it('is the finest whose sides fit, however many voxels it holds', () => {
    expect(sliceLevelFor(META.levels, 64)).toBe(0)
    expect(sliceLevelFor(META.levels, 63)).toBe(1)
    expect(sliceLevelFor(META.levels, 32)).toBe(1)
    expect(sliceLevelFor(META.levels, 16)).toBe(2)
    // Past the 256³ a brick may hold, as a slice is a plane of it.
    const huge: VolumeLevel[] = [
      { size: [600, 600, 600], scale: [1, 1, 1] },
      { size: [300, 300, 300], scale: [2, 2, 2] },
    ]
    expect(sliceLevelFor(huge, 600)).toBe(0)
  })

  it('is the coarsest when none fits', () => {
    expect(sliceLevelFor(META.levels, 10)).toBe(2)
  })
})

describe('the slices’ layout', () => {
  it('draws each at its µm, the side views by the view from above, in the room there is', () => {
    // 100 µm across, 50 down, 40 deep, in 290 × 300 less a gap of 10: 2 CSS pixels a µm.
    const { stretch, views } = layoutOf([100, 50, 40], { width: 290, height: 300 }, 10)
    expect(stretch).toBe(1)
    expect(views).toEqual({
      z: { width: 200, height: 100 },
      x: { width: 80, height: 100 },
      y: { width: 200, height: 80 },
    })
  })

  it('fits whichever way is tighter', () => {
    const { views } = layoutOf([100, 50, 40], { width: 1000, height: 100 }, 10)
    // 90 CSS pixels down for 90 µm.
    expect(views.z).toEqual({ width: 100, height: 50 })
    expect(views.x).toEqual({ width: 40, height: 50 })
  })

  it('stretches a thin stack’s depth to a quarter of the shorter side', () => {
    // 1313 × 875 µm, 42 deep: drawn 218.75 deep, so 5.2 times; a CSS pixel a µm.
    const room = { width: 1313 + 218.75 + 8, height: 875 + 218.75 + 8 }
    const { stretch, views } = layoutOf([1313, 875, 42], room, 8)
    expect(stretch).toBeCloseTo(875 / 4 / 42)
    expect(views.z).toEqual({ width: 1313, height: 875 })
    expect(views.x.width).toBeCloseTo(218.75)
    expect(views.y.height).toBeCloseTo(218.75)
  })

  it('draws nothing in no room', () => {
    const { views } = layoutOf([10, 10, 10], { width: 4, height: 4 }, 8)
    expect(views.z).toEqual({ width: 0, height: 0 })
  })
})

describe('a slice’s colours', () => {
  it('leaves each value as it is through grey', () => {
    const grey = lookupOf('grey')
    for (const value of [0, 1, 3, 127, 128, 254, 255]) {
      expect([...grey.subarray(value * 3, value * 3 + 3)]).toEqual([value, value, value])
    }
  })

  it('goes through a preset’s stops, and between them', () => {
    const hot = lookupOf('hot')
    const at = (value: number) => [...hot.subarray(value * 3, value * 3 + 3)]
    expect(at(0)).toEqual([0, 0, 0])
    expect(at(102)).toEqual([230, 26, 0])
    expect(at(255)).toEqual([255, 255, 255])
    // Halfway from 0.4 to 0.8 of the range: halfway from its second stop to its third.
    expect(at(153)).toEqual([242, 121, 0])
  })

  it('starts at a preset’s first stop, whatever its colour', () => {
    const coolWarm = lookupOf('coolWarm')
    expect([...coolWarm.subarray(0, 3)]).toEqual([59, 77, 191])
    expect([...coolWarm.subarray(255 * 3)]).toEqual([181, 5, 38])
  })
})

/** A slice of `size`, one plane of it, 8 bits a channel: each voxel's x + 10y + 100z, or that,
 * and that plus 1 and 2 in colour. */
function sliceOf(size: Triple, channels = 1): Voxels {
  const samples = new Uint8Array(size[0] * size[1] * size[2] * channels)
  for (let z = 0; z < size[2]; z++) {
    for (let y = 0; y < size[1]; y++) {
      for (let x = 0; x < size[0]; x++) {
        const k = ((z * size[1] + y) * size[0] + x) * channels
        for (let c = 0; c < channels; c++) samples[k + c] = x + 10 * y + 100 * z + c
      }
    }
  }
  const header = { sample: 'u8', channels, level: 0, size, at: [0, 0, 0], scale: [1, 1, 1] }
  return { header: { ...header, voxelUm: [1, 1, 1] }, samples } as Voxels
}
/** The red of each pixel, row by row. */
const reds = ({ width, pixels }: { width: number; pixels: Uint8ClampedArray }) => {
  const rows: number[][] = []
  for (let k = 0; k < pixels.length; k += 4) {
    if ((k / 4) % width === 0) rows.push([])
    rows.at(-1)!.push(pixels[k]!)
  }
  return rows
}

describe('a slice’s pixels', () => {
  const grey = lookupOf('grey')

  it('shows the view from above x across and y down', () => {
    const drawn = pixelsOf(sliceOf([3, 2, 1]), 'z', grey)
    expect([drawn.width, drawn.height]).toEqual([3, 2])
    expect(reds(drawn)).toEqual([
      [0, 1, 2],
      [10, 11, 12],
    ])
    expect([...drawn.pixels.subarray(4, 8)]).toEqual([1, 1, 1, 255])
  })

  it('turns the view along x, z across and y down, so its y lies along the first’s', () => {
    const drawn = pixelsOf(sliceOf([1, 2, 3]), 'x', grey)
    expect([drawn.width, drawn.height]).toEqual([3, 2])
    expect(reds(drawn)).toEqual([
      [0, 100, 200],
      [10, 110, 210],
    ])
  })

  it('shows the view along y x across and z down', () => {
    const drawn = pixelsOf(sliceOf([3, 1, 2]), 'y', grey)
    expect([drawn.width, drawn.height]).toEqual([3, 2])
    expect(reds(drawn)).toEqual([
      [0, 1, 2],
      [100, 101, 102],
    ])
  })

  it('colours one value a voxel through its preset', () => {
    const drawn = pixelsOf(sliceOf([1, 1, 1]), 'z', lookupOf('hot'))
    expect([...drawn.pixels]).toEqual([0, 0, 0, 255])
    const brighter = sliceOf([1, 1, 1])
    ;(brighter.samples as Uint8Array)[0] = 102
    expect([...pixelsOf(brighter, 'z', lookupOf('hot')).pixels]).toEqual([230, 26, 0, 255])
  })

  it('keeps a colour voxel’s own colours', () => {
    const drawn = pixelsOf(sliceOf([2, 1, 1], 3), 'z', lookupOf('hot'))
    expect([...drawn.pixels]).toEqual([0, 1, 2, 255, 1, 2, 3, 255])
  })
})

describe('the box’s planes', () => {
  const bounds = [0, 30, 0, 22, 0, 28]

  it('are none for the whole', () => {
    expect(planesOf(WHOLE, bounds)).toEqual([])
  })

  it('are one for each side moved in, facing what it keeps', () => {
    expect(planesOf({ from: [0.5, 0, 0], to: [1, 1, 1] }, bounds)).toEqual([
      { origin: [15, 0, 0], normal: [1, 0, 0] },
    ])
    expect(planesOf({ from: [0, 0.5, 0.25], to: [0.1, 1, 0.75] }, bounds)).toEqual([
      { origin: [3, 0, 0], normal: [-1, 0, 0] },
      { origin: [0, 11, 0], normal: [0, 1, 0] },
      { origin: [0, 0, 7], normal: [0, 0, 1] },
      { origin: [0, 0, 21], normal: [0, 0, -1] },
    ])
  })

  it('lie across the volume’s bounds wherever they begin', () => {
    expect(planesOf({ from: [0, 0, 0], to: [1, 0.5, 1] }, [0, 1, 10, 20, 0, 1])).toEqual([
      { origin: [0, 15, 0], normal: [0, -1, 0] },
    ])
  })
})

describe('WebGL2', () => {
  it('is there when a canvas gives a context, which is let go', () => {
    let lost = 0
    const gl = {
      getExtension: (name: string) =>
        name === 'WEBGL_lose_context' ? { loseContext: () => (lost += 1) } : null,
    }
    const canvas = { getContext: (kind: string) => (kind === 'webgl2' ? gl : null) }
    expect(hasWebgl2(() => canvas as unknown as HTMLCanvasElement)).toBe(true)
    expect(lost).toBe(1)
  })

  it('is not when none does', () => {
    const canvas = { getContext: () => null }
    expect(hasWebgl2(() => canvas as unknown as HTMLCanvasElement)).toBe(false)
  })
})
