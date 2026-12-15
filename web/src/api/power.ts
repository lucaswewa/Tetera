/**
 * Power's two steps (P4.11a, ADR-0024): an action asked for, then confirmed with the request's
 * token, once, within 30 s. The request says what would run, and whether it is a dry run, for a
 * person to read before confirming; nothing runs until they do. The Settings tab's restart asks
 * through them, and the Power tab does (P4.11d), as one feature never imports another. A hardware
 * job queued or running refuses an action, naming the job, unless it is forced.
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
