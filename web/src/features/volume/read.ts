// A volume's voxels for drawing (P4.10c, ADR-0042): the whole volume as one brick, at the level
// that fits the view, as the volume's own samples; kept by the page, so a volume opened again, or
// another view of it, isn't read again. A read given up, as a page left does, is given up at the
// server too, where a brick waiting its turn is never made.
import type { Api } from '../../api/client'
import { brick, type VolumeMeta, type Voxels } from '../../api/media'
import { Kept } from './cache'
import { levelFor, voxelsOf } from './level'

/** What the page keeps: every volume's, together. */
export const kept = new Kept<Voxels>()

/** A volume read at a level: its voxels, and the level. */
export interface Read {
  readonly level: number
  readonly voxels: Voxels
}

/** Volume `meta`'s voxels at the level that fits `pixels` device pixels, from `into` if it keeps
 * them, else from the server, then kept there. */
export async function readVolume(
  api: Api,
  meta: VolumeMeta,
  pixels: number,
  signal: AbortSignal,
  into: Kept<Voxels> = kept,
): Promise<Read> {
  const level = levelFor(meta.levels, pixels)
  const voxels = voxelsOf(meta.levels[level]!)
  const key = `${meta.id} ${voxels}`
  const had = into.get(key)
  if (had !== undefined) return { level, voxels: had }
  const got = await brick(api, meta.id, { voxels, raw: true }, { signal })
  into.put(key, got, got.samples.byteLength)
  return { level, voxels: got }
}
