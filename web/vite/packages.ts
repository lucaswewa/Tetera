// A Vite plugin of the app's own (P4.01a′, ADR-0035): it records the packages the bundle's
// modules came from, in `dist/.packages.json`, for the licence check's first tier, what ships;
// each with its licence, which About lists, from the server's licences' route (P4.11c′).
import { readFileSync } from 'node:fs'
import path from 'node:path'
import type { Plugin } from 'vite'

/** A package in the bundle. */
export interface BundledPackage {
  name: string
  version: string
  /** Its licence, an SPDX expression; none when it gives none. */
  licence: string | null
}

/** What the bundle's record takes from a package's `package.json`. */
export interface Manifest {
  version: string
  licence: string | null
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
 * The packages `ids` came from, each once, by name and version, sorted, with their licences.
 * `manifest` reads a package's version and licence from its folder.
 */
export function bundledPackages(
  ids: Iterable<string>,
  manifest: (dir: string) => Manifest,
): BundledPackage[] {
  const found = new Map<string, BundledPackage>()
  for (const id of ids) {
    const pkg = packageOf(id)
    if (pkg === undefined) continue
    const { version, licence } = manifest(pkg.dir)
    found.set(`${pkg.name}@${version}`, { name: pkg.name, version, licence })
  }
  return [...found.values()].sort((a, b) =>
    a.name === b.name ? a.version.localeCompare(b.version) : a.name.localeCompare(b.name),
  )
}

/** A `package.json`'s fields, as far as the record reads them. */
interface PackageJson {
  version?: string
  license?: string | { type?: string }
  licenses?: (string | { type?: string })[]
}

/**
 * The licence a `package.json` gives, as the licence check reads it: `license`, an expression or
 * an old `{ type }`; or the old `licenses`, any of which may be chosen.
 */
export function licenceOf(manifest: PackageJson): string | null {
  const kind = (one: string | { type?: string }) =>
    typeof one === 'string' ? one : (one.type ?? null)
  if (manifest.license !== undefined) return kind(manifest.license)
  const list = (manifest.licenses ?? []).map(kind).filter((one) => one !== null)
  return list.length === 0 ? null : `(${list.join(' OR ')})`
}

function manifestIn(dir: string): Manifest {
  const manifest = JSON.parse(readFileSync(path.join(dir, 'package.json'), 'utf8')) as PackageJson
  return { version: manifest.version ?? '0.0.0', licence: licenceOf(manifest) }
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
      const packages = bundledPackages(this.getModuleIds(), manifestIn)
      this.emitFile({
        type: 'asset',
        fileName: RECORD,
        source: `${JSON.stringify(packages, null, 2)}\n`,
      })
    },
  }
}
