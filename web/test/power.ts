// The power Thing by hand (P4.11d): its actions, made dry runs by the server or not; a request
// refused while a hardware job is queued or running, unless forced, and its confirmation too;
// each request kept, its token confirmed once; each refusal in the server's words; and a
// connection that records each restart the page expects.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import type { PowerAction } from '../src/api/power'
import { SOCKETS } from '../src/api/sockets'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets } from './sockets'
import things from './things.json'

/** `body` answered as JSON. */
const json = (body: unknown, status = 200): Recorded => ({
  status,
  type: 'application/json',
  body: JSON.stringify(body),
})

/** Each action as the server describes it. */
const ACTIONS: { action: PowerAction; what: string; commands: string[] }[] = [
  {
    action: 'restart_service',
    what: "Restarts Tetera's service",
    commands: ['systemctl restart --no-block tetera.service'],
  },
  { action: 'restart_wsl', what: 'Restarts WSL', commands: ['schtasks.exe /Run /TN restart'] },
  { action: 'reboot', what: 'Reboots the PC', commands: ['shutdown.exe /r /t 5'] },
  { action: 'shutdown', what: 'Shuts the PC down', commands: ['shutdown.exe /s /t 5'] },
]

/** A server whose power actions act, unless `world.dryRun`, with no job running. */
export function powerWorld() {
  const world = {
    /** Whether the server makes every request a dry run. */
    dryRun: false,
    /** The hardware jobs queued or running, as a refusal names them. */
    jobs: [] as string[],
    /** Why the actions can't be read, if they can't. */
    unread: undefined as string | undefined,
    /** What a request's answer waits for, if anything. */
    requestAfter: undefined as Promise<void> | undefined,
    /** What a confirmation's answer waits for, if anything. */
    confirmAfter: undefined as Promise<void> | undefined,
    /** Whether the server goes as a confirmation is read, before it answers, as a restart may. */
    confirmGone: false,
    /** Why the next confirmation is refused, if it is, beyond a job. */
    refusesConfirm: undefined as string | undefined,
    /** How long a request waits for its confirmation, s. */
    within: 30,
    /** Each command's output, for a confirmation that runs. */
    output: ['ran'] as string[],
  }
  /** The requests made, by token, and whether each was forced and a dry run. */
  const requests = new Map<string, { action: PowerAction; dryRun: boolean; force: boolean }>()
  /** What each request and confirmation sent, in order. */
  const sent: [string, unknown][] = []
  const commands = (action: PowerAction) => ACTIONS.find((one) => one.action === action)!.commands
  /** An action's answer: its output, or its refusal in the server's words. */
  const answer = (path: string, output: unknown, detail?: string) => {
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  }
  /** The refusal the jobs make of `action`, unless there are none. */
  const refusedFor = (action: PowerAction) =>
    world.jobs.length === 0
      ? undefined
      : `busy: ${action} is refused while a hardware job is queued or running: ${world.jobs.join(', ')}. Wait for it to end, cancel it, or force the action`
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/power/actions') {
      if (world.unread !== undefined)
        return response(json({ detail: world.unread, status: 500, title: 'Internal' }, 500))
      return response(
        json({ dry_run: world.dryRun, confirm_within_s: world.within, actions: ACTIONS }),
      )
    }
    const body = request.method === 'POST' ? ((await request.json()) as unknown) : undefined
    if (path === '/power/request') {
      sent.push([path, body])
      await world.requestAfter
      const { action, dry_run, force } = body as {
        action: PowerAction
        dry_run: boolean
        force: boolean
      }
      const refused = force ? undefined : refusedFor(action)
      if (refused !== undefined) return answer(path, null, refused)
      const token = `token-${String(requests.size + 1)}`
      const dryRun = dry_run || world.dryRun
      requests.set(token, { action, dryRun, force })
      return answer(path, {
        token,
        action,
        dry_run: dryRun,
        commands: commands(action),
        expires: '2026-12-15T09:00:30Z',
      })
    }
    if (path === '/power/confirm') {
      sent.push([path, body])
      await world.confirmAfter
      const { token } = body as { token: string }
      const asked = requests.get(token)
      requests.delete(token)
      if (world.confirmGone) throw new TypeError('Failed to fetch')
      const refusal = world.refusesConfirm
      world.refusesConfirm = undefined
      if (asked === undefined)
        return answer(path, null, `not_found: no request waits for the token "${token}"`)
      if (refusal !== undefined) return answer(path, null, refusal)
      const refused = asked.force ? undefined : refusedFor(asked.action)
      if (refused !== undefined) return answer(path, null, refused)
      return answer(path, {
        action: asked.action,
        dry_run: asked.dryRun,
        commands: commands(asked.action),
        output: asked.dryRun ? [] : world.output,
      })
    }
    return response(answers.notFound as Recorded)
  })
  const fake = fakeSockets()
  const state = shallowRef<ConnectionState>('online')
  /** How many restarts the page expects now, and how many it has forgotten. */
  const restarts = { expected: 0, forgotten: 0 }
  const provide = {
    [CONNECTION as symbol]: {
      state,
      start: () => undefined,
      restarting: shallowRef(false),
      expectRestart: () => (restarts.expected += 1),
      forgetRestart: () => {
        restarts.expected -= 1
        restarts.forgotten += 1
      },
    },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  return { world, api, sent, provide, state, restarts, fake }
}
