// Covers: src/ui/, src/main.ts, src/app/App.vue, src/features/welcome/
// The tokens in Chromium (ADR-0037): each colour token's value, in both schemes and with each
// accent, is what the stylesheet's reader works out, so the contrast test measures what the
// browser draws; and the page follows the computer's scheme unless `data-theme` names one.

import { readFileSync } from 'node:fs'
import { isColour, readRules, resolveColour, rootTokens, type Colour } from '../src/ui/css.ts'
import { ACCENTS, SCHEMES, type Accent } from '../src/ui/theme.ts'
import { expect, test } from './fixtures.ts'

const rules = readRules(readFileSync(new URL('../src/ui/tokens.css', import.meta.url), 'utf8'))

/** A computed colour as Chromium gives it: `rgb()`, `rgba()` or `color(srgb …)`. */
function computed(text: string): Colour {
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
function near(a: Colour, b: Colour): boolean {
  const channels = [a.r - b.r, a.g - b.g, a.b - b.b].every((d) => Math.abs(d) <= 0.5 / 255 + 1e-6)
  return channels && Math.abs(a.alpha - b.alpha) <= 0.01
}

const show = (c: Colour) =>
  `${[c.r, c.g, c.b].map((v) => (v * 255).toFixed(1)).join(' ')} / ${c.alpha.toFixed(2)}`

test('each colour token is what the reader works out, in both schemes with each accent', async ({
  page,
}) => {
  await page.goto('/')
  const wrong: string[] = []
  let compared = 0
  for (const scheme of SCHEMES) {
    for (const accent of [undefined, ...ACCENTS] as (Accent | undefined)[]) {
      const tokens = rootTokens(rules, accent === undefined ? {} : { 'data-accent': accent })
      const names = [...tokens.keys()].filter((name) => isColour(name, tokens))
      const seen = await page.evaluate(
        ({ scheme, accent, names }) => {
          const root = document.documentElement
          root.dataset.theme = scheme
          if (accent === undefined) delete root.dataset.accent
          else root.dataset.accent = accent
          const probe = document.createElement('div')
          document.body.append(probe)
          const out = names.map((name) => {
            probe.style.backgroundColor = `var(${name})`
            return getComputedStyle(probe).backgroundColor
          })
          probe.remove()
          return out
        },
        { scheme, accent, names },
      )
      names.forEach((name, i) => {
        const want = resolveColour(`var(${name})`, tokens, scheme)
        const got = computed(seen[i] ?? '')
        compared++
        if (!near(got, want)) {
          wrong.push(
            `${name}, ${scheme}, ${accent ?? 'no accent'}: Chromium ${show(got)}, the reader ${show(want)}`,
          )
        }
      })
    }
  }
  expect(wrong).toEqual([])
  expect(compared).toBeGreaterThan(2 * 10 * 25)
})

test('the build ships the tokens as written, light-dark() and color-mix() and all', async ({
  page,
}) => {
  await page.goto('/')
  const shipped = await page.evaluate(() => {
    const declared = (name: string) =>
      [...document.styleSheets]
        .flatMap((sheet) => [...sheet.cssRules])
        .filter((rule): rule is CSSStyleRule => rule instanceof CSSStyleRule)
        .map((rule) => rule.style.getPropertyValue(name).trim())
        .find((value) => value !== '')
    return { page: declared('--surface-page'), tint: declared('--accent-tint') }
  })
  expect(shipped.page).toMatch(/^light-dark\(/)
  expect(shipped.tint).toMatch(/^light-dark\(\s*color-mix\(in srgb/)
})

test("the page follows the computer's scheme, unless data-theme names one", async ({ page }) => {
  const tokens = rootTokens(rules)
  const want = (name: string, scheme: 'light' | 'dark') =>
    resolveColour(`var(${name})`, tokens, scheme)
  const looks = () =>
    page.evaluate(() => {
      const style = (element: Element | null) => (element ? getComputedStyle(element) : undefined)
      return {
        page: style(document.body)?.backgroundColor ?? '',
        title: style(document.querySelector('h1'))?.color ?? '',
        text: style(document.querySelector('main p'))?.color ?? '',
      }
    })
  const expectLooks = async (scheme: 'light' | 'dark') => {
    await expect
      .poll(async () => {
        const seen = await looks()
        return (
          seen.page !== '' &&
          near(computed(seen.page), want('--surface-page', scheme)) &&
          near(computed(seen.title), want('--text-title', scheme)) &&
          near(computed(seen.text), want('--text-muted', scheme))
        )
      }, `the page, its title and its text, in ${scheme}`)
      .toBe(true)
  }

  await page.emulateMedia({ colorScheme: 'dark' })
  await page.goto('/')
  await expectLooks('dark')
  await page.emulateMedia({ colorScheme: 'light' })
  await expectLooks('light')
  await page.evaluate(() => {
    document.documentElement.dataset.theme = 'dark'
  })
  await expectLooks('dark')
  await page.emulateMedia({ colorScheme: 'dark' })
  await page.evaluate(() => {
    document.documentElement.dataset.theme = 'light'
  })
  await expectLooks('light')
})
