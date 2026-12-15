// What About makes of what the server says (P4.11c′): the build's short commit and the links
// to its source and its user's guide, from the repository the build names; the platform and the
// compute in words; and a list of packages counted by licence. Pure, so they are tested
// without a page.
import type { Package } from '../../api/about'
import type { components } from '../../api/schema'

/** What the server is built from. */
export type Build = components['schemas']['system_build_value']

/** The operating system it runs on. */
export type Platform = components['schemas']['system_platform_value']

/** Where the camera renders. */
export type Compute = components['schemas']['system_compute_value']

/** The host's memory. */
export type Memory = components['schemas']['system_memory_value']

/** A disk of the data root or the scratch root. */
export type Disk = components['schemas']['system_disks_value'][number]

/** How often the `system` Thing's properties are read, ms: all of them at once, as a Thing
 * reads those it polls together, at the shortest interval asked of it. */
export const EVERY = 10_000

/** The user's guide, in the source (P4.12b). */
export const GUIDE = 'docs/user-guide'

/** The commit as it is shown: its first seven. */
export const shortCommit = (commit: string) => commit.slice(0, 7)

/** The address of a repository's page, without the slash it may end with. */
const root = (repository: string) => repository.replace(/\/+$/, '')

/** The commit's page in the repository, when both are known. */
export function commitLink(build: Build | undefined): string | undefined {
  const { repository, commit } = build ?? {}
  if (!repository || !commit) return undefined
  return `${root(repository)}/commit/${commit}`
}

/** The user's guide as this build has it: in the repository at its commit, or on `main` when
 * the commit isn't known; none without the repository. */
export function guideLink(build: Build | undefined): string | undefined {
  const { repository, commit } = build ?? {}
  if (!repository) return undefined
  return `${root(repository)}/tree/${commit || 'main'}/${GUIDE}`
}

/** A licence and the packages under it. */
export interface Counted {
  licence: string | undefined
  count: number
}

/** The licences of `packages`, each with how many are under it, the most first, then by name;
 * those that give none last. */
export function byLicence(packages: readonly Package[]): Counted[] {
  const counts = new Map<string | undefined, number>()
  for (const one of packages) {
    const licence = one.licence ?? undefined
    counts.set(licence, (counts.get(licence) ?? 0) + 1)
  }
  return [...counts]
    .map(([licence, count]) => ({ licence, count }))
    .sort(
      (a, b) =>
        Number(a.licence === undefined) - Number(b.licence === undefined) ||
        b.count - a.count ||
        (a.licence ?? '').localeCompare(b.licence ?? ''),
    )
}

/** The packages, by name, then version. */
export const sorted = (packages: readonly Package[]) =>
  [...packages].sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version))
