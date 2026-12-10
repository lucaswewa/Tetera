// A Vite plugin of the app's own (P4.01a′, ADR-0035): it records the packages the bundle's
// modules came from, in `dist/.packages.json`, for the licence check's first tier, what ships.
import { readFileSync } from 'node:fs'
import path from 'node:path'
import type { Plugin } from 'vite'

/** A package in the bundle. */
export interface BundledPackage {
  name: string
  version: string
}

/** Where the record is written, in the build's folder. */
export const RECORD = '.packages.json'

/**
 * The folder of the package a module came from, and its name; undefined for the app's own
 * modules and for virtual ones. The last `node_modules/` wins, for a package nested in another.
 */
export function packageOf(id: string): { dir: string; name: string } | undefined {
  if (id.startsWith('\0')) return undefined
  const file = id.split('?')[0] ?? id
  const marker = `${path.sep}node_modules${path.sep}`
  const at = file.lastIndexOf(marker)
  if (at < 0) return undefined
  const rest = file.slice(at + marker.length).split(path.sep)
  const parts = rest[0]?.startsWith('@') ? rest.slice(0, 2) : rest.slice(0, 1)
  if (parts.length === 0 || parts.some((p) => p === '')) return undefined
  return { dir: file.slice(0, at + marker.length) + parts.join(path.sep), name: parts.join('/') }
}

/**
 * The packages `ids` came from, each once, by name and version, sorted. `version` reads a
 * package's version from its folder.
 */
export function bundledPackages(
  ids: Iterable<string>,
  version: (dir: string) => string,
): BundledPackage[] {
  const found = new Map<string, BundledPackage>()
  for (const id of ids) {
    const pkg = packageOf(id)
    if (pkg === undefined) continue
    const v = version(pkg.dir)
    found.set(`${pkg.name}@${v}`, { name: pkg.name, version: v })
  }
  return [...found.values()].sort((a, b) =>
    a.name === b.name ? a.version.localeCompare(b.version) : a.name.localeCompare(b.name),
  )
}

function versionIn(dir: string): string {
  const manifest = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8')) as {
    version?: string
  }
  return manifest.version ?? '0.0.0'
}

/**
 * The plugin: after the bundle is made, its packages are written beside it. Every module of the
 * build's graph counts, not only those a chunk renders: `vue`'s own entry only re-exports
 * `@vue/runtime-dom`, and renders nothing, but ships as much as the rest.
 */
export function recordPackages(): Plugin {
  return {
    name: 'tetera:record-packages',
    apply: 'build',
    generateBundle() {
      const packages = bundledPackages(this.getModuleIds(), versionIn)
      this.emitFile({
        type: 'asset',
        fileName: RECORD,
        source: `${JSON.stringify(packages, null, 2)}\n`,
      })
    },
  }
}
