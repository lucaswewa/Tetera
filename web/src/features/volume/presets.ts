// How a volume's voxels are seen (P4.10c, ADR-0042): a colour map, chosen from presets, over the
// range of the volume's samples, and an opacity ramp over the same range, clear up to one point,
// dense from another. A volume in colour keeps its own colours, and its ramp is over each voxel's
// darkness, as a stained section's dark parts are its matter.

/** The presets, by name. */
export const PRESETS = ['grey', 'hot', 'coolWarm'] as const
export type Preset = (typeof PRESETS)[number]

/** A colour at a point of the range, from 0 to 1: the point, then red, green and blue, 0 to 1. */
export type Stop = readonly [at: number, r: number, g: number, b: number]

/** Each preset's colours, from the range's least to its most. */
export const STOPS: Record<Preset, readonly Stop[]> = {
  grey: [
    [0, 0, 0, 0],
    [1, 1, 1, 1],
  ],
  hot: [
    [0, 0, 0, 0],
    [0.4, 0.9, 0.1, 0],
    [0.8, 1, 0.85, 0],
    [1, 1, 1, 1],
  ],
  coolWarm: [
    [0, 0.23, 0.3, 0.75],
    [0.5, 0.87, 0.87, 0.87],
    [1, 0.71, 0.02, 0.15],
  ],
}

/** How a volume is seen: its preset, and its ramp's ends, from 0 to 1 of the range. */
export interface Seen {
  readonly preset: Preset
  /** Clear up to here. */
  readonly clear: number
  /** Dense from here. */
  readonly dense: number
}

export const SEEN: Seen = { preset: 'grey', clear: 0.5, dense: 0.99 }

/** The share of a volume's voxels its first ramp leaves clear, and the share under where it is
 * dense: half of them clear, the top hundredth dense. */
export const CLEAR = 0.5
export const DENSE_FROM = 0.99

/** The opacity at a voxel the ramp makes dense: under 1, so what lies behind still shows. */
export const DENSE = 0.8

/** The ramp's points over `range`: the voxel's value, and its opacity. Its ends are kept apart,
 * the dense one after the clear, so that one at the other's place is still a ramp, if steep. */
export function ramp(
  { clear, dense }: Seen,
  [least, most]: readonly [number, number],
): [number, number][] {
  const span = most - least || 1
  const from = least + Math.min(clear, dense) * span
  const to = Math.max(least + Math.max(clear, dense) * span, from + span * 1e-3)
  return clear <= dense
    ? [
        [from, 0],
        [to, DENSE],
      ]
    : [
        [from, DENSE],
        [to, 0],
      ]
}

/** The colour map's points over `range`: the value, then red, green and blue. */
export function colours(
  preset: Preset,
  [least, most]: readonly [number, number],
): [number, number, number, number][] {
  return STOPS[preset].map(([at, r, g, b]) => [least + at * (most - least), r, g, b])
}

/** A colour's darkness, from 0 for white to 255 for black: its luminance's, as BT.709 weighs
 * red, green and blue, taken from 255. */
export const darknessOf = (r: number, g: number, b: number): number =>
  255 - Math.round(0.2126 * r + 0.7152 * g + 0.0722 * b)

/** A colour volume's voxels, each red, green and blue together, with its darkness as a fourth:
 * what its ramp is over. */
export function withDarkness(rgb: Uint8Array): Uint8Array {
  const out = new Uint8Array((rgb.length / 3) * 4)
  for (let i = 0, j = 0; i < rgb.length; i += 3, j += 4) {
    const [r, g, b] = [rgb[i]!, rgb[i + 1]!, rgb[i + 2]!]
    out[j] = r
    out[j + 1] = g
    out[j + 2] = b
    out[j + 3] = darknessOf(r, g, b)
  }
  return out
}

/** The least and the most of `samples` that are numbers: 0 and 1 if none is, and the most just
 * past the least if all are the same, so that a ramp over them still spans something. */
export function rangeOf(samples: ArrayLike<number>): [number, number] {
  let [least, most] = [Infinity, -Infinity]
  for (let i = 0; i < samples.length; i++) {
    const value = samples[i]!
    if (!Number.isFinite(value)) continue
    if (value < least) least = value
    if (value > most) most = value
  }
  if (least > most) return [0, 1]
  return least === most ? [least, least + 1] : [least, most]
}

/** What the ramp is over, a voxel at a time: a colour volume's darkness, or the samples. */
function* rampedOf(samples: ArrayLike<number>, channels: number): Generator<number> {
  if (channels === 3) {
    for (let i = 0; i < samples.length; i += 3) {
      yield darknessOf(samples[i]!, samples[i + 1]!, samples[i + 2]!)
    }
  } else {
    for (let i = 0; i < samples.length; i++) yield samples[i]!
  }
}

/** The first ramp for a volume of `channels`: its ends where [CLEAR] and [DENSE_FROM] of its
 * voxels that are numbers lie, as fractions of the range, read from a histogram of 1,000 bins;
 * the volume's range, and the ends as [SEEN]'s if none is a number. */
export function firstRamp(
  samples: ArrayLike<number>,
  channels: number,
): { range: [number, number]; clear: number; dense: number } {
  const range: [number, number] = channels === 3 ? [0, 255] : rangeOf(samples)
  const [least, most] = range
  const bins = new Uint32Array(1_000)
  let n = 0
  for (const value of rampedOf(samples, channels)) {
    if (!Number.isFinite(value)) continue
    const bin = Math.min(
      bins.length - 1,
      Math.floor(((value - least) / (most - least)) * bins.length),
    )
    bins[bin]! += 1
    n += 1
  }
  if (n === 0) return { range, clear: SEEN.clear, dense: SEEN.dense }
  /** The fraction of the range under which `share` of the voxels lie. */
  const under = (share: number) => {
    let seen = 0
    for (let bin = 0; bin < bins.length; bin++) {
      seen += bins[bin]!
      if (seen >= share * n) return (bin + 1) / bins.length
    }
    return 1
  }
  return { range, clear: under(CLEAR), dense: under(DENSE_FROM) }
}
