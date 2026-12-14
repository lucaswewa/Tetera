// The level a volume is drawn at (P4.10c): the finest that fits the view and the most voxels, the
// coarsest when none does.
import { describe, expect, it } from 'vitest'
import type { VolumeLevel } from '../../api/media'
import { levelFor, MOST, voxelsOf } from './level'

/** A volume of 2048 × 1536 × 64, its levels halved in x and y, then in z too once near cubes. */
const LEVELS: VolumeLevel[] = [
  { size: [2048, 1536, 64], scale: [1, 1, 1] },
  { size: [1024, 768, 64], scale: [2, 2, 1] },
  { size: [512, 384, 32], scale: [4, 4, 2] },
  { size: [256, 192, 16], scale: [8, 8, 4] },
  { size: [128, 96, 8], scale: [16, 16, 8] },
]

describe('the level drawn', () => {
  it('counts its voxels', () => {
    expect(voxelsOf(LEVELS[2]!)).toBe(512 * 384 * 32)
    expect(MOST).toBe(16_777_216)
  })

  it('is the finest whose longest side fits the view', () => {
    // Its longest side within the pixels, and its voxels within the most.
    expect(levelFor(LEVELS, 600, Infinity)).toBe(2)
    expect(levelFor(LEVELS, 512, Infinity)).toBe(2)
    expect(levelFor(LEVELS, 511, Infinity)).toBe(3)
    expect(levelFor(LEVELS, 4096, Infinity)).toBe(0)
  })

  it('is the finest of the most voxels or fewer, when the view would take more', () => {
    // Level 1 fits 1,200 pixels, but holds 50 million voxels: level 2 holds 6.3 million.
    expect(levelFor(LEVELS, 1_200)).toBe(2)
    expect(levelFor(LEVELS, 1_200, 512 * 384 * 32)).toBe(2)
    expect(levelFor(LEVELS, 1_200, 512 * 384 * 32 - 1)).toBe(3)
    expect(levelFor(LEVELS, 4096, 1024 * 768 * 64)).toBe(1)
  })

  it('is the coarsest when none fits', () => {
    expect(levelFor(LEVELS, 100)).toBe(4)
    expect(levelFor(LEVELS, 4096, 10)).toBe(4)
    expect(levelFor(LEVELS.slice(0, 1), 100)).toBe(0)
  })
})
