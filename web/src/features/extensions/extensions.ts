// The extensions as their section shows them (P4.11b″): each installed one, what it is and adds,
// what this start did with it and what the next will, whether that waits for a restart, and what
// may be asked of it. Pure, so they are tested without a page.
import type { components } from '../../api/schema'

/** An extension installed, as the next start will find it. */
export type Installed = components['schemas']['extensions_installed_value'][number]

/** An extension in this start's load plan. */
export type Planned = components['schemas']['extensions_plan_value'][number]

/** An extension whose next start differs from this one's. */
export type Pending = components['schemas']['extensions_pending_value'][number]

/** What an extension's manifest says. */
export type About = NonNullable<Installed['about']>

/** What a start does with an extension. */
export type Does = Planned['does']

/** The kinds of extension, as their manifests name them. */
export const KINDS = ['rust', 'python'] as const

/** Whether `kind` is one of `KINDS`. */
export const knownKind = (kind: string): kind is (typeof KINDS)[number] =>
  (KINDS as readonly string[]).includes(kind)

/** How often the extensions are read, ms: none of their properties is observed, and a change is
 * read again at once. */
export const EVERY = 5_000

/** A package's file, as a person chooses it: a zip, `.tetx` (ADR-0025). */
export const PACKAGE = '.tetx'

/** What an extension adds, in the section's order. */
export const ADDS = ['nodes', 'workflows', 'panels', 'permissions'] as const

/** A kind of thing an extension adds. */
export type Adds = (typeof ADDS)[number]

/** What may be asked of an extension: enabled, disabled, removed, or its removal undone. */
export type Change = 'enable' | 'disable' | 'remove' | 'keep'

/** The action each change asks for: *Keep* is `enable`, which withdraws a removal. */
export const ACTIONS = {
  enable: 'enable',
  disable: 'disable',
  remove: 'remove',
  keep: 'enable',
} as const satisfies Record<Change, string>

/** What a start does, or did, with an extension: its version, and why if it says. */
export interface Start {
  version: string
  does: Does
  why: string | undefined
}

/** An extension as the section shows it. */
export interface Row {
  id: string
  /** Its name, or its id when its manifest isn't known. */
  name: string
  publisher: string | undefined
  license: string | undefined
  kind: string | undefined
  description: string | undefined
  /** What it adds, each kind with any. */
  adds: { kind: Adds; names: string[] }[]
  /** What this start did with it: none for one installed since. */
  now: Start | undefined
  /** What the next start will do with it. */
  next: Start
  /** Whether the next start differs from this one, as the server says: a change waiting. */
  waits: boolean
  /** What may be asked of it, in the section's order. */
  changes: Change[]
}

/** What may be asked of an extension in `state`: its removal undone, once asked; else enabled
 * or disabled, and removed. One whose state can't be read may only be removed. */
export function changesOf(state: Installed['state']): Change[] {
  if (state === null || state === undefined) return ['remove']
  if (state.remove) return ['keep']
  return [state.enabled ? 'disable' : 'enable', 'remove']
}

/** A start, its `why` only if it says anything. */
const startOf = ({ version, does, why }: Omit<Start, 'why'> & { why?: string | null }): Start => ({
  version,
  does,
  why: why === null || why === undefined || why === '' ? undefined : why,
})

/** The section's rows: each extension installed, by its name, with what `plan`, this start's, did
 * with it, and whether it is `pending`. One whose manifest isn't read, as one asked to be removed
 * isn't, is as `known` last had it. */
export function rowsOf(
  installed: readonly Installed[],
  plan: readonly Planned[],
  pending: readonly Pending[],
  known: ReadonlyMap<string, About> = new Map(),
): Row[] {
  return installed
    .map((one): Row => {
      const about = one.about ?? known.get(one.id)
      const planned = plan.find((each) => each.id === one.id)
      return {
        id: one.id,
        name: about?.name ?? one.id,
        publisher: about?.publisher,
        license: about?.license,
        kind: about?.kind,
        description: about?.description,
        adds: ADDS.map((kind) => ({ kind, names: about?.[kind] ?? [] })).filter(
          (each) => each.names.length > 0,
        ),
        now: planned && startOf(planned),
        next: startOf(one.next),
        waits: pending.some((each) => each.id === one.id),
        changes: changesOf(one.state),
      }
    })
    .sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id))
}
