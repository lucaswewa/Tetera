// The schemes and the accents the tokens offer (ADR-0037). tokens.css styles each accent
// under `[data-accent]`, and a test holds the two lists to each other.

/** The two schemes, as `color-scheme` and `light-dark()` know them. */
export const SCHEMES = ['light', 'dark'] as const

/** The accents, by the name `data-accent` takes; the first is the default, the root's own. */
export const ACCENTS = [
  'magenta',
  'amaranth',
  'violet',
  'fern',
  'mantis',
  'hunter',
  'midnight',
  'dusk',
  'harbor',
] as const

export type Accent = (typeof ACCENTS)[number]
