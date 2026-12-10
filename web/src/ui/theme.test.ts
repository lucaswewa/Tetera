import { describe, expect, it } from 'vitest'
import { ACCENTS, applyLook, DEFAULT_LOOK, readLook, THEMES } from './theme'

describe('a kept look', () => {
  it('is read back as kept, each part', () => {
    for (const theme of THEMES) {
      for (const accent of ACCENTS) {
        expect(readLook(JSON.stringify({ theme, accent }))).toEqual({ theme, accent })
      }
    }
  })

  it('is the default where a part is missing or not offered, and wholly where unreadable', () => {
    expect(readLook(undefined)).toEqual(DEFAULT_LOOK)
    expect(readLook('{"theme":"dark"}')).toEqual({ theme: 'dark', accent: 'magenta' })
    expect(readLook('{"accent":"fern","theme":"sepia"}')).toEqual({
      theme: 'system',
      accent: 'fern',
    })
    expect(readLook('{"theme":"DARK","accent":"Fern"}')).toEqual(DEFAULT_LOOK)
    for (const wrong of ['', '{', 'null', '"dark"', '[]', '5', '{"theme":1,"accent":true}']) {
      expect(readLook(wrong), wrong).toEqual(DEFAULT_LOOK)
    }
  })

  it('is applied to the root: a named scheme, or none for the computer, and the accent', () => {
    const root = document.createElement('html')
    applyLook(root, { theme: 'dark', accent: 'fern' })
    expect({ ...root.dataset }).toEqual({ theme: 'dark', accent: 'fern' })
    applyLook(root, { theme: 'system', accent: 'magenta' })
    expect({ ...root.dataset }).toEqual({ accent: 'magenta' })
  })
})
