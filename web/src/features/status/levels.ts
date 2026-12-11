// The instrument's levels (P4.04b), as the `status` Thing rolls them up: the app takes its
// roll-up as it is, never weighing the subsystems again (OScope's W2.2). Each level has an icon
// and a word, never its colour alone; and a change of the roll-up is a notice.
import type { Level as NoticeLevel } from '../../ui/notices'
import type { IconName } from '../../ui/icons'

/** A level the server says. */
export type Known = 'ok' | 'degraded' | 'fault'

/** A level as the app shows it: the server's, or Unknown without one. */
export type Level = Known | 'unknown'

/** A subsystem's health: its name, its level and why. */
export interface Subsystem {
  readonly name: string
  readonly level: Known
  readonly reasons: readonly string[]
}

/** The instrument's health, as the `status` Thing's `status` says it. */
export interface Status {
  readonly level: Known
  readonly subsystems: readonly Subsystem[]
  /** When the server read it. */
  readonly at: string
}

const KNOWN: readonly string[] = ['ok', 'degraded', 'fault']

/** Each level's icon, and its colour's token. */
export const LOOKS: Readonly<Record<Level, { icon: IconName; colour: string }>> = {
  ok: { icon: 'success', colour: 'var(--success)' },
  degraded: { icon: 'warning', colour: 'var(--warning)' },
  fault: { icon: 'failure', colour: 'var(--danger)' },
  unknown: { icon: 'unknown', colour: 'var(--text-muted)' },
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const isKnown = (value: unknown): value is Known =>
  typeof value === 'string' && KNOWN.includes(value)

/** `value` read as a status: undefined for one not of its shape. */
export function readStatus(value: unknown): Status | undefined {
  if (!isRecord(value) || !isKnown(value.level) || typeof value.at !== 'string') return undefined
  if (!Array.isArray(value.subsystems)) return undefined
  const subsystems: Subsystem[] = []
  for (const one of value.subsystems as unknown[]) {
    if (!isRecord(one) || typeof one.name !== 'string' || !isKnown(one.level)) return undefined
    if (!Array.isArray(one.reasons) || !one.reasons.every((r) => typeof r === 'string')) {
      return undefined
    }
    subsystems.push({ name: one.name, level: one.level, reasons: one.reasons as string[] })
  }
  return { level: value.level, subsystems, at: value.at }
}

/** What a change of the roll-up says: its notice's level, its words' key and why. */
export interface Said {
  readonly level: NoticeLevel
  readonly key: Known
  readonly why: string
}

/** Why the instrument is at its level: each subsystem at it, with its reasons. */
export function why(status: Status): string {
  return status.subsystems
    .filter((one) => one.level === status.level)
    .map((one) => `${one.name}: ${one.reasons.join(', ')}`)
    .join('; ')
}

/**
 * What the roll-up's change from `before` to `now` says: nothing for the first level known, nor
 * for the same level again; Fault a failure, Degraded a warning, OK again a success.
 */
export function said(before: Known | undefined, now: Status): Said | undefined {
  if (before === undefined || before === now.level) return undefined
  const level = now.level === 'fault' ? 'failure' : now.level === 'degraded' ? 'warning' : 'success'
  return { level, key: now.level, why: why(now) }
}
