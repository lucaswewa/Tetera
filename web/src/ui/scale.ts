// Lengths in µm on a picture: the scale bar's (P4.06c′), and a place's decimals.

/** The shortest a scale bar is, CSS pixels. */
export const LEAST = 60

/** The scale bar's length, µm: of 1, 2 or 5 × 10ⁿ, the shortest that is at least `least` CSS
 * pixels long at `perPixel` µm a CSS pixel. */
export function barLength(perPixel: number, least = LEAST): number | undefined {
  if (!(perPixel > 0) || !Number.isFinite(perPixel)) return undefined
  const wanted = least * perPixel
  // A hair under, so a length that is exactly enough isn't lost to rounding.
  const enough = wanted * (1 - 1e-9)
  for (let power = Math.floor(Math.log10(wanted)); ; power++) {
    for (const leading of [1, 2, 5]) {
      const length = Number((leading * 10 ** power).toPrecision(1))
      if (length >= enough) return length
    }
  }
}

/** The decimal places a length in µm is shown with, so a step of `pixel` µm shows. */
export const places = (pixel: number): number => Math.max(0, Math.ceil(-Math.log10(pixel)))
