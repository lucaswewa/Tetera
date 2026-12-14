// The level a volume is drawn at (P4.10c, ADR-0042): the finest whose every side fits in the
// view's device pixels, and whose voxels are no more than the most drawn; the coarsest when none
// is. A finer level would be drawn no sharper than the screen shows it, and would cost the
// reading, the page's memory and the GPU's for nothing.
import type { VolumeLevel } from '../../api/media'

/** The most voxels drawn: 256³, the brick route's default. */
export const MOST = 256 ** 3

/** A level's voxels. */
export const voxelsOf = ({ size: [w, h, d] }: VolumeLevel) => w * h * d

/** The level of `levels`, the finest first, to draw in a view of `pixels` device pixels across
 * its longer side, of `most` voxels or fewer. */
export function levelFor(levels: readonly VolumeLevel[], pixels: number, most = MOST): number {
  const fits = levels.findIndex(
    (level) => Math.max(...level.size) <= pixels && voxelsOf(level) <= most,
  )
  return fits === -1 ? levels.length - 1 : fits
}
