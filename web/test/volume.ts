// A volume's answers by hand (P4.10c): its metadata, and a brick's bytes as the server sends
// them, a TVOL header then the voxels, for the volume feature's tests.
import type { VolumeMeta, VoxelsHeader } from '../src/api/media'

/** A volume of 64 × 48 × 16 voxels of 16 bits, 0.5 µm by 2 µm, with two coarser levels. */
export const META: VolumeMeta = {
  id: 'stack',
  channels: 1,
  sample: 'u16',
  pixel_size_um: 0.5,
  z_step_um: 2,
  levels: [
    { size: [64, 48, 16], scale: [1, 1, 1] },
    { size: [32, 24, 16], scale: [2, 2, 1] },
    { size: [16, 12, 8], scale: [4, 4, 2] },
  ],
}

/** The header of the whole of `meta` at `level`, as the server gives it. */
export function headerOf(meta: VolumeMeta, level: number): VoxelsHeader {
  const { size, scale } = meta.levels[level]!
  const [side, depth] = [meta.pixel_size_um ?? 0, meta.z_step_um ?? 0]
  return {
    sample: meta.sample,
    channels: meta.channels,
    level,
    size,
    at: [0, 0, 0],
    scale,
    voxelUm: [side * scale[0], side * scale[1], depth * scale[2]],
  }
}

/** `header` and `samples` as the server sends them. */
export function encoded(
  header: VoxelsHeader,
  samples: Uint8Array | Uint16Array | Float32Array,
): ArrayBuffer {
  const bytes = new Uint8Array(64 + samples.byteLength)
  const view = new DataView(bytes.buffer)
  view.setUint32(0, 0x54_56_4f_4c)
  view.setUint16(4, 1, true)
  view.setUint8(6, ['u8', 'u16', 'f32'].indexOf(header.sample))
  view.setUint8(7, header.channels)
  view.setUint32(8, header.level, true)
  const triples = [header.size, header.at, header.scale]
  triples.forEach((triple, k) =>
    triple.forEach((n, j) => view.setUint32(12 + 12 * k + 4 * j, n, true)),
  )
  header.voxelUm.forEach((um, j) => view.setFloat32(48 + 4 * j, um, true))
  bytes.set(new Uint8Array(samples.buffer, samples.byteOffset, samples.byteLength), 64)
  return bytes.buffer
}

/** The samples of the whole of `meta` at `level`: each voxel's number, from 0, modulo 4096. */
export function samplesOf(meta: VolumeMeta, level: number): Uint16Array {
  const [w, h, d] = meta.levels[level]!.size
  return Uint16Array.from({ length: w * h * d * meta.channels }, (_, k) => k % 4096)
}
