// `index.html`'s first lines apply the kept look before the app starts (ADR-0037): held here
// to what the app's own store reads and applies, for every kind of kept value.
import { describe, expect, it } from 'vitest'
import page from '../../../index.html?raw'
import { ACCENTS, applyLook, LOOK_KEY, readLook, THEMES } from '../../ui/theme'

const script = /<script>([\s\S]*?)<\/script>/.exec(page)?.[1] ?? ''

/** The root as the page's lines leave it, with `kept` in storage, or storage refusing. */
function firstPaint(kept: string | null | Error): Record<string, string | undefined> {
  const root = document.createElement('html')
  const storage = {
    getItem(key: string) {
      expect(key).toBe(LOOK_KEY)
      if (kept instanceof Error) throw kept
      return kept
    },
  }
  new Function('localStorage', 'document', script)(storage, { documentElement: root })
  return { ...root.dataset }
}

/** The root as the store leaves it, from the same kept value. */
function store(kept: string | null | Error): Record<string, string | undefined> {
  const root = document.createElement('html')
  applyLook(root, readLook(typeof kept === 'string' ? kept : undefined))
  return { ...root.dataset }
}

describe("index.html's first lines", () => {
  it('come before the app, as a plain script', () => {
    expect(script).toContain(LOOK_KEY)
    expect(page.indexOf(script)).toBeLessThan(page.indexOf('type="module"'))
  })

  it('apply what the store would, for every look and every kind of wrong one', () => {
    const kept: (string | null | Error)[] = [
      null,
      new Error('storage refused'),
      '',
      '{',
      'null',
      '"dark"',
      '[]',
      '{"theme":"sepia","accent":"teal"}',
      '{"theme":"dark"}',
      '{"accent":"fern"}',
      ...THEMES.flatMap((theme) => ACCENTS.map((accent) => JSON.stringify({ theme, accent }))),
    ]
    for (const value of kept) expect(firstPaint(value), String(value)).toEqual(store(value))
  })
})
