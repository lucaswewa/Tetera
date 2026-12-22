import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import Icon from './Icon.vue'
import { ICON_NAMES, ICONS, readSvg, type IconName } from './icons'

describe('an icon', () => {
  it('beside text says nothing to a screen reader', () => {
    const svg = mount(Icon, { props: { name: 'accent' } }).find('svg')
    expect(svg.attributes('aria-hidden')).toBe('true')
    expect(svg.attributes('role')).toBeUndefined()
    expect(svg.attributes('aria-label')).toBeUndefined()
    expect(svg.attributes('focusable')).toBe('false')
  })

  it('alone is an image with its label', () => {
    const svg = mount(Icon, { props: { name: 'theme-dark', label: 'Dark' } }).find('svg')
    expect(svg.attributes('role')).toBe('img')
    expect(svg.attributes('aria-label')).toBe('Dark')
    expect(svg.attributes('aria-hidden')).toBeUndefined()
  })

  it("is drawn from its file, inline, in the text's colour, at the tokens' sizes", () => {
    const icon = mount(Icon, { props: { name: 'theme-light' } })
    const svg = icon.find('svg')
    expect(svg.attributes('viewBox')).toBe(ICONS['theme-light'].viewBox)
    expect(svg.attributes('fill')).toBe('currentColor')
    expect(icon.findAll('path').map((p) => p.attributes('d'))).toEqual(ICONS['theme-light'].paths)
    expect(svg.classes()).toEqual(['icon'])
    expect(mount(Icon, { props: { name: 'accent', large: true } }).classes()).toContain('large')
  })

  it("holds every name in the registry, each read from the package's file", () => {
    expect(ICON_NAMES).toEqual([
      'theme-light',
      'theme-dark',
      'theme-system',
      'accent',
      'check',
      'close',
      'chevron-down',
      'info',
      'success',
      'warning',
      'failure',
      'control',
      'scan',
      'gallery',
      'workspace',
      'settings',
      'logging',
      'about',
      'power',
      'no-server',
      'unknown',
      'cancelled',
      'start',
      'stop',
      'crosshair',
      'roi',
      'histogram',
      'saturation',
      'profiles',
      'crop',
      'whole-sensor',
      'halt',
      'home',
      'move-to',
      'reset',
      'left',
      'right',
      'up',
      'down',
      'z-up',
      'z-down',
      'add',
      'remove',
      'undo',
      'redo',
      'print',
      'steady',
    ])
    for (const name of ICON_NAMES) {
      expect(ICONS[name].viewBox, name).toBe('0 -960 960 960')
      expect(ICONS[name].paths.length, name).toBe(1)
    }
  })

  it('reads only a file of paths, and refuses any other', () => {
    const two = '<svg viewBox="0 0 24 24"><path d="M0 0h1"/><path d="M1 1h1" /></svg>'
    expect(readSvg(two)).toEqual({ viewBox: '0 0 24 24', paths: ['M0 0h1', 'M1 1h1'] })
    for (const wrong of [
      '<svg viewBox="0 0 24 24"><circle r="1"/></svg>',
      '<svg viewBox="0 0 24 24"><path d="M0 0"/><g><path d="M1 1"/></g></svg>',
      '<svg><path d="M0 0"/></svg>',
      '<svg viewBox="0 0 24 24"></svg>',
      '<p>no</p><svg viewBox="0 0 24 24"><path d="M0 0"/></svg>',
    ]) {
      expect(() => readSvg(wrong), wrong).toThrow()
    }
  })

  it("takes only the registry's names", () => {
    // @ts-expect-error: a name not in the registry fails the type check.
    const wrong: IconName = 'no-such'
    expect(ICON_NAMES).not.toContain(wrong)
  })
})
