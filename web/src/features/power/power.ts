// What the Power tab makes of the server's answers (P4.11d): how long is left to confirm a
// request, and what an action came to, its outcome or its refusal. Pure, so they are tested
// without a page.
import { refusedForJob, type PowerOutcome } from '../../api/power'

/** How often the actions are read again, ms: they change only with the server's configuration. */
export const EVERY = 60_000

/** The whole seconds left to confirm a request answered at `asked`, which waits `within` s, at
 * `now`, both on the page's clock in ms: none once its time is up. */
export function secondsLeft(asked: number, within: number, now: number): number {
  return Math.max(0, Math.ceil(within - (now - asked) / 1_000))
}

/** What an action came to: its outcome; or its refusal in the server's words, and whether a
 * hardware job refused it, which *Force* asks past; or, for a restart, the server gone before it
 * answered, as it restarts. */
export type End = { outcome: PowerOutcome } | { refused: string; forJob: boolean } | { gone: true }

/** `error` as an action's refusal. */
export function refusal(error: unknown): End {
  return {
    refused: error instanceof Error ? error.message : String(error),
    forJob: refusedForJob(error),
  }
}

/** The output of an outcome's commands worth showing: those that said something, trimmed. */
export const said = (outcome: PowerOutcome) =>
  outcome.output.map((one) => one.trim()).filter((one) => one !== '')
