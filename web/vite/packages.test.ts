// @vitest-environment node
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import { bundledPackages, licenceOf, packageOf } from './packages'

const nm = (...parts: string[]) => path.join('/w', 'node_modules', ...parts)

describe("the bundle's packages", () => {
  it('names the package a module came from, scoped or nested', () => {
    expect(packageOf(nm('vue', 'dist', 'vue.runtime.esm-bundler.js'))).toEqual({
      dir: nm('vue'),
      name: 'vue',
    })
    expect(packageOf(nm('@vue', 'shared', 'dist', 'shared.js'))).toEqual({
      dir: nm('@vue', 'shared'),
      name: '@vue/shared',
    })
    expect(packageOf(nm('a', 'node_modules', 'b', 'index.js?v=1'))?.name).toBe('b')
  })

  it("leaves out the app's own modules and virtual ones", () => {
    expect(packageOf('/w/src/main.ts')).toBeUndefined()
    expect(packageOf('\0plugin-vue:export-helper')).toBeUndefined()
    expect(packageOf(nm(''))).toBeUndefined()
  })

  it('lists each package once, by name and version, sorted, with its licence', () => {
    const versions: Record<string, string> = {
      [nm('vue')]: '3.5.46',
      [nm('@vue', 'shared')]: '3.5.46',
      [nm('a', 'node_modules', 'vue')]: '3.4.0',
    }
    const licences: Record<string, string | null> = { [nm('@vue', 'shared')]: null }
    const ids = [
      nm('vue', 'a.js'),
      '/w/src/App.vue',
      nm('@vue', 'shared', 'b.js'),
      nm('vue', 'c.js'),
      nm('a', 'node_modules', 'vue', 'd.js'),
    ]
    const manifest = (dir: string) => ({
      version: versions[dir] ?? '?',
      licence: dir in licences ? licences[dir]! : 'MIT',
    })
    expect(bundledPackages(ids, manifest)).toEqual([
      { name: '@vue/shared', version: '3.5.46', licence: null },
      { name: 'vue', version: '3.4.0', licence: 'MIT' },
      { name: 'vue', version: '3.5.46', licence: 'MIT' },
    ])
  })

  it("reads a package's licence as the licence check does", () => {
    expect(licenceOf({ license: 'MIT OR Apache-2.0' })).toBe('MIT OR Apache-2.0')
    expect(licenceOf({ license: { type: 'BSD-3-Clause' } })).toBe('BSD-3-Clause')
    expect(licenceOf({ license: {} })).toBeNull()
    expect(licenceOf({ licenses: [{ type: 'MIT' }, 'Apache-2.0', {}] })).toBe('(MIT OR Apache-2.0)')
    expect(licenceOf({ licenses: [] })).toBeNull()
    expect(licenceOf({})).toBeNull()
  })
})
