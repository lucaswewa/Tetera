// What Tetera is made of (P4.11c′): the licences of the server's crates and of the app's
// packages, and the notices some of them ask to be shown, from a route the API's document
// leaves out. An answer that isn't what it says is refused, as the media's are.
import type { Api, Limits } from './client'
import { ApiError } from './errors'

/** The licences' route. */
export const LICENCES = '/api/v1/about/licences'

/** A crate or a package that Tetera is made of. */
export interface Package {
  name: string
  version: string
  /** Its licence, an SPDX expression; none when it gives none. */
  licence: string | null
}

/** The licences of what Tetera is made of. */
export interface Licences {
  /** The crates built into the server. */
  crates: Package[]
  /** The packages in the app's bundle. */
  packages: Package[]
  /** Why the app's packages aren't listed, when they aren't. */
  packagesUnread: string | undefined
  /** The third-party notices, Markdown. */
  notices: string
}

const notLicences = (why: string) => new ApiError('server', `not the licences: ${why}`)

const isText = (value: unknown): value is string => typeof value === 'string'

/** A list of packages, from the answer's `field`: refused unless each has a name and version. */
function packagesOf(body: Record<string, unknown>, field: string): Package[] {
  const list = body[field]
  if (!Array.isArray(list)) throw notLicences(`no ${field}`)
  return list.map((one: unknown) => {
    const { name, version, licence } = (one ?? {}) as Record<string, unknown>
    if (!isText(name) || !isText(version)) throw notLicences(`a part of ${field} unnamed`)
    return { name, version, licence: isText(licence) ? licence : null }
  })
}

/** The licences, from the route's answer: refused unless it has them all. */
export function readLicences(answer: unknown): Licences {
  if (typeof answer !== 'object' || answer === null) throw notLicences('not an object')
  const body = answer as Record<string, unknown>
  if (!isText(body.notices)) throw notLicences('no notices')
  const unread = body.packages_unread
  return {
    crates: packagesOf(body, 'crates'),
    packages: packagesOf(body, 'packages'),
    packagesUnread: isText(unread) ? unread : undefined,
    notices: body.notices,
  }
}

/** The licences of the server's crates and the app's packages, and the notices. */
export const licences = (api: Api, limits?: Limits) =>
  api.get(LICENCES, async (response) => readLicences(await response.json()), limits)
