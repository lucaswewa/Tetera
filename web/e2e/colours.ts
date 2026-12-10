// Colours as Chromium computes them, read and compared with the stylesheet's reader's (ADR-0037).

import type { Colour } from '../src/ui/css.ts'

/** A computed colour as Chromium gives it: `rgb()`, `rgba()` or `color(srgb …)`. */
export function computed(text: string): Colour {
  const rgb = /^rgba?\(([\d.]+), ([\d.]+), ([\d.]+)(?:, ([\d.]+))?\)$/.exec(text)
  if (rgb) {
    const [r, g, b] = [rgb[1], rgb[2], rgb[3]].map((v) => Number(v) / 255)
    return { r: r ?? 0, g: g ?? 0, b: b ?? 0, alpha: Number(rgb[4] ?? 1) }
  }
  const srgb = /^color\(srgb ([\d.e-]+) ([\d.e-]+) ([\d.e-]+)(?: \/ ([\d.]+))?\)$/.exec(text)
  if (srgb) {
    return {
      r: Number(srgb[1]),
      g: Number(srgb[2]),
      b: Number(srgb[3]),
      alpha: Number(srgb[4] ?? 1),
    }
  }
  throw new Error(`Chromium gave \`${text}\`, which this spec doesn't read`)
}

/** Within half a level of a byte on each channel, and a hundredth of alpha. */
export function near(a: Colour, b: Colour): boolean {
  const channels = [a.r - b.r, a.g - b.g, a.b - b.b].every((d) => Math.abs(d) <= 0.5 / 255 + 1e-6)
  return channels && Math.abs(a.alpha - b.alpha) <= 0.01
}

export const show = (c: Colour) =>
  `${[c.r, c.g, c.b].map((v) => (v * 255).toFixed(1)).join(' ')} / ${c.alpha.toFixed(2)}`
