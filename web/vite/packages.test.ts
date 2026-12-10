// @vitest-environment node
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import { bundledPackages, packageOf } from './packages'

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

  it('lists each package once, by name and version, sorted', () => {
    const versions: Record<string, string> = {
      [nm('vue')]: '3.5.46',
      [nm('@vue', 'shared')]: '3.5.46',
      [nm('a', 'node_modules', 'vue')]: '3.4.0',
    }
    const ids = [
      nm('vue', 'a.js'),
      '/w/src/App.vue',
      nm('@vue', 'shared', 'b.js'),
      nm('vue', 'c.js'),
      nm('a', 'node_modules', 'vue', 'd.js'),
    ]
    expect(bundledPackages(ids, (dir) => versions[dir] ?? '?')).toEqual([
      { name: '@vue/shared', version: '3.5.46' },
      { name: 'vue', version: '3.4.0' },
      { name: 'vue', version: '3.5.46' },
    ])
  })
})
