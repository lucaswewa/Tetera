/**
 * Power's two steps (P4.11a, ADR-0024): an action asked for, then confirmed with the request's
 * token, once, within 30 s. The request says what would run, and whether it is a dry run, for a
 * person to read before confirming; nothing runs until they do. The Settings tab's restart asks
 * through them, and the Power tab does (P4.11d), as one feature never imports another. A hardware
 * job queued or running refuses an action, naming the job, unless it is forced.
 *
 * A confirmed restart may stop the server before its answer is read: `systemctl --no-block`
 * returns at once. So the connection expects the restart before it is confirmed, and forgets it
 * if the server refuses (P4.12a, found by Checkpoint G's workflow).
 */
import { act } from './actions'
import type { Api, Limits } from './client'
import { ApiError } from './errors'
import type { components } from './schema'

/** A power action. */
export type PowerAction = components['schemas']['power_request_input']['action']

/** A request, waiting for its confirmation. */
export type PowerRequest = components['schemas']['power_request_output']

/** A confirmed request's end: what it ran, or would have, and each command's output. */
export type PowerOutcome = components['schemas']['power_confirm_output']

/** The actions, each with what it does and its commands, and whether the server makes every
 * request a dry run. */
export type PowerActions = components['schemas']['power_actions_value']

/** How an action is asked for. */
export interface Asking {
  /** A dry run, which runs nothing: the server may make every request one anyway. */
  dryRun?: boolean
  /** Asked while a hardware job is queued or running, which would otherwise refuse it. */
  force?: boolean
}

/** The actions that restart the server, after which the app expects it back. */
export const RESTARTS: readonly PowerAction[] = ['restart_service', 'restart_wsl']

/** Asks for `action`: the request to confirm. A server that makes every request a dry run
 * says so in it. */
export function askPower(
  api: Api,
  action: PowerAction,
  { dryRun = false, force = false }: Asking = {},
  limits?: Limits,
): Promise<PowerRequest> {
  return act(api, '/power/request', { action, dry_run: dryRun, force }, limits)
}

/** Whether `error` is a refusal for a hardware job queued or running, which *force* asks past:
 * the power Thing's only refusal that is `busy` once it has started. */
export const refusedForJob = (error: unknown) =>
  error instanceof ApiError && error.reason === 'busy'

/** Confirms `request`, by its token: what it ran, or would have. */
export function confirmPower(
  api: Api,
  request: PowerRequest,
  limits?: Limits,
): Promise<PowerOutcome> {
  return act(api, '/power/confirm', { token: request.token }, limits)
}

/** What follows a restart: the connection, which shows the server away for it. */
export interface Restarts {
  expectRestart(): void
  forgetRestart(): void
}

/** A confirmation of a restart whose answer the server went before giving: the restart, under
 * way. */
export const GONE = 'gone'

/** Confirms `request` as `confirmPower` does. When it restarts the server, not as a dry run,
 * `restarts` expects the restart first, as the server may stop before its answer is read, and
 * forgets it if the server refuses. The server gone before it answered is `GONE`. */
export async function confirmExpecting(
  api: Api,
  request: PowerRequest,
  restarts: Restarts,
  limits?: Limits,
): Promise<PowerOutcome | typeof GONE> {
  const restart = !request.dry_run && RESTARTS.includes(request.action)
  if (restart) restarts.expectRestart()
  try {
    return await confirmPower(api, request, limits)
  } catch (error) {
    if (!restart) throw error
    if (error instanceof ApiError && error.kind === 'network') return GONE
    restarts.forgetRestart()
    throw error
  }
}
