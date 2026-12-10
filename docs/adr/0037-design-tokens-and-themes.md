# ADR-0037: Design tokens and themes

- Status: Accepted
- Date: 2026-12-10
- Phase: P4.02a

## Context

- **The app's look is OScope's** (plan §6.13), which OScope measured from a running app and wrote down in its `look.md`: quiet grey surfaces a shade apart, one accent, compact, thin titles. Its values are taken here as facts and written fresh (ADR-0002).
- **Every component from P4.02b on** needs one vocabulary for colours, sizes and times, in a light and a dark scheme, with a choice of accents.
- **The bar is WCAG 2.2's AA.** A palette passes or fails pair by pair, and a later change can break a pair nobody looks at.
- **The browser can do the work:** `light-dark()`, `color-mix()` and `color-scheme` are in every browser this app runs in (ADR-0035).
- **OScope's ADR-0041 and its W0.2 notes,** read under ADR-0002: colours in one file, roles rather than shades, the theme as `color-scheme`, the accent as an attribute, the pairs listed and tested from the stylesheet. Its pairs test found no fault in the look; its rule on colours found one outside the tokens at once.

## Decision

1. **Tokens are CSS custom properties on the root,** in `web/src/ui/tokens.css`. It is the only file in `src/` where a colour is written: a test reads every other one, its CSS and its strings, and refuses hex, colour functions and named colours. The stylesheet's reader, `ui/css.ts`, is left out of that scan, as its messages name the functions it reads.
2. **A colour token is a role,** not a shade: a surface, text, a line, a state, the accent. Each has a light and a dark value, `light-dark(light, dark)`.
3. **The scheme is the root's `color-scheme`:** `light dark`, which follows the computer as it changes with no script, unless `data-theme` names `light` or `dark`. Choosing and keeping it is P4.02a′'s.
4. **The accent is `data-accent`,** one of nine, on the root or on any element; magenta without it. Each accent states four values: its fill, what is written on the fill, its colour as text in each scheme, and its **shade**, the opposite of its writing. The rest is mixed from the fill with `color-mix(in srgb, …)`, in a rule for the root and every element that names an accent, so a nested accent takes its own:
   - under the pointer and held down, the fill moved 12.5 % and 27.5 % towards its shade, away from its writing, so the writing reads better and never worse;
   - the tint, a tenth of the fill over white in light and a third over black in dark.
   
   Magenta's come to OScope's measured values, each channel within two levels.
5. **The pairs are listed,** in `ui/pairs.ts`: which token may be written or drawn on which, 53 pairs.
   - Text needs 4.5 to 1 (1.4.3). The allowance of 3 for large text isn't used: one rule, and thin titles gain from it.
   - A line that marks a control (a field's border, the focus ring, a state's mark) needs 3 to 1 (1.4.11).
   - Each is measured in both schemes with no accent named and with each of the nine: 1,060 checks. A failure names the pair, its ratio, the scheme and the accent.
   - A pair that isn't listed isn't promised. Two kinds OScope's look falls short on aren't listed: a field's border on the greys, and danger's text under the pointer in light.
6. **The test reads the stylesheet itself,** with the app's own reader: the rules and the cascade to the root (`:root`, `html` and attribute selectors, by specificity and order; `@media` only when asked), and each colour worked out as CSS says: `var()` with its fallback, `light-dark()` by the scheme, `color-mix(in srgb)` with CSS Color 5's weights and alpha, hex and `rgb()`. It refuses what it doesn't know rather than guess. The ratio is WCAG 2.2's, from sRGB's transfer function. A spec holds the reader to Chromium: every colour token's computed value, in both schemes with each accent, within half a level.
7. **Sizes:** type, spacing and controls in `rem`, following the reader's text size; hairlines, corners and the focus ring in `px`. One density, compact. A token named `--control…` is a target, and none is under 24 px (2.5.8); a switch's track or a checkbox's box is drawn inside one.
8. **Focus from the keyboard** is one ring for every control: 2 px of the accent's text colour, 2 px away (2.4.7, 2.4.13).
9. **Motion** has two durations and one curve. For a reader who asks for less, the durations are zero, and a base rule stops every animation and transition (2.3.3). Every spec asks for less motion, so nothing waits on a transition; and an uncaught error in the page fails a spec.
10. **The typeface is the system's.** No font is shipped.
11. **The base styles,** `ui/base.css`: a reset, the body's surface and type, thin titles in the title's colour, links, the ring, the selection's tint, thin scrollbars. Every value a token.
12. **The build's CSS target is the browsers that have `light-dark()`:** Chromium 123, Firefox 120 and Safari 17.5, all of 2024 or before. For an older target, Vite's minifier, lightningcss, rewrites each `light-dark()` as a pair of its own variables. That draws the same at the root, but it is settled where a token is declared rather than where it is used, and it isn't the stylesheet the reader reads. A spec checks that the served stylesheet still holds `light-dark()` and `color-mix()`.

## Consequences

- **Gains:**
  - A scheme or an accent is an attribute: no component knows which is on.
  - Every allowed pair is proven to read with every accent, and a token that breaks one fails by name.
  - The reader is checked against the browser, so what the test measures is what is drawn.
- **Costs:**
  - The reader must learn each CSS function the tokens come to use, or its test refuses the token.
  - The app needs a browser from 2024 or later: Chromium 123, Firefox 120, Safari 17.5.
- **To watch:**
  - **Thin titles need a light weight** in the system's typeface. WSL's has none, and draws them regular.
  - **A pair not listed** may meet in a component; P4.02b and P4.02c list the pairs their components use, or keep to these.

## Alternatives considered

- **Two sets of values,** under `[data-theme='dark']` and again under a media query: the dark values written twice, or a script to follow the computer.
- **Mixing the fill always towards black** under the pointer, as OScope's measured magenta does: mantis, with dark writing, came to 4.40 held down.
- **Tokens in TypeScript,** written out as CSS by the build: one step more, for what the cascade already does.
- **Colours in OKLCH:** more even mixes, but the reader would need its arithmetic, and the look was measured in sRGB.
- **The contrast test given the values by hand:** quicker, but it would test a copy, not the stylesheet that ships.
