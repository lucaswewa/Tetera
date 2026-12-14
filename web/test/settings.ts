// The settings and Power by hand (P4.11a): the settings as the server views them, read at
// `/settings/settings`; `set_log_filter` and `set_roots` keeping what they are given, as the
// server does, each told as `changed` on the settings' socket once it is open, or refused in the
// server's words; and Power's request and confirmation, a dry run or not, each refusable.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { RestartReason, SettingsView } from '../src/features/settings/settings'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { eventOf, fakeSockets } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** The configuration's roots and filter, as the server runs on them. */
export const DATA_ROOT = '/var/lib/tetera'
export const SCRATCH_ROOT = '/var/lib/tetera/scratch'
export const CONFIGURED_FILTER = 'info'

/** The settings as a server views them with nothing kept: none waits for a restart. */
export function freshView(): SettingsView {
  return {
    settings: { data: { root: null, scratch: null }, log: { filter: null } },
    file: `${DATA_ROOT}/settings/settings.toml`,
    log_filter: CONFIGURED_FILTER,
    data_root: DATA_ROOT,
    scratch_root: SCRATCH_ROOT,
    log_filter_configured: CONFIGURED_FILTER,
    restart_needed: [],
  }
}

/** A root's reason to restart, as the server words it, for `kept`, or none if it is in use. */
function rootReason(
  what: 'data_root' | 'scratch_root',
  kept: string | null | undefined,
  running: string,
): RestartReason[] {
  if (kept === null || kept === undefined || kept === running) return []
  const name = what === 'data_root' ? 'data' : 'scratch'
  return [
    { what, why: `The ${name} root moves to ${kept} at the next start: it is ${running} now.` },
  ]
}

/**
 * A server whose settings and Power are as `world` has them, each call kept in `asked`; and the
 * world the app's stores need, to `provide`.
 */
export function settingsWorld() {
  const asked: string[] = []
  const world = {
    view: freshView(),
    /** The extensions' changes waiting for the next start, which the settings list after the
     * roots'. */
    extensions: [] as RestartReason[],
    /** Why the settings can't be read, if they can't. */
    unread: undefined as string | undefined,
    /** Why the next change to the filter or a root is refused, if it is. */
    refusing: undefined as string | undefined,
    /** What a change's answer waits for, if anything. */
    changeAfter: undefined as Promise<void> | undefined,
    /** Whether the server makes every power request a dry run. */
    dryRun: true,
    /** What a power request's answer waits for, if anything. */
    requestAfter: undefined as Promise<void> | undefined,
    /** Why a power request is refused, and why its confirmation is, if they are. */
    refusesRequest: undefined as string | undefined,
    refusesConfirm: undefined as string | undefined,
  }
  /** The settings as the server answers them: what waits, listed again. */
  const viewed = (): SettingsView => {
    const { view } = world
    view.restart_needed = [
      ...rootReason('data_root', view.settings.data.root, view.data_root),
      ...rootReason('scratch_root', view.settings.data.scratch, view.scratch_root),
      ...world.extensions,
    ]
    return structuredClone(view)
  }
  /** An action's answer: its output, or its refusal in the server's words. */
  const answer = (path: string, output: unknown, detail?: string) => {
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  }
  const fake = fakeSockets()
  /** Tells the settings as they are now, as the server does after a change, if their socket
   * is open. */
  const tellChanged = (view: SettingsView) => {
    const socket = fake.opened.findLast((one) => one.url.endsWith('/settings/ws'))
    socket?.tell(eventOf('changed', view))
  }
  /** A change made as `change` says, told, and answered; or refused, and nothing changed. */
  const changed = async (path: string, change: (view: SettingsView) => void) => {
    await world.changeAfter
    const refusal = world.refusing
    world.refusing = undefined
    if (refusal !== undefined) return answer(path, null, refusal)
    change(world.view)
    const view = viewed()
    tellChanged(view)
    return answer(path, view)
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'POST' ? await request.text() : ''
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/settings/settings') {
      if (world.unread !== undefined)
        return response(json({ detail: world.unread, status: 500, title: 'Internal' }, 500))
      return response(json(viewed()))
    }
    if (path === '/settings/set_log_filter') {
      const { filter } = JSON.parse(body) as { filter?: string | null }
      return changed(path, (view) => {
        view.settings.log.filter = filter ?? null
        view.log_filter = filter ?? view.log_filter_configured
      })
    }
    if (path === '/settings/set_roots') {
      const given = JSON.parse(body) as { data?: string | null; scratch?: string | null }
      return changed(path, (view) => {
        if ('data' in given) view.settings.data.root = given.data ?? null
        if ('scratch' in given) view.settings.data.scratch = given.scratch ?? null
      })
    }
    if (path === '/power/request') {
      await world.requestAfter
      const { action } = JSON.parse(body) as { action: string }
      const commands = ['systemctl restart tetera.service']
      const request = {
        token: 'token-1',
        action,
        dry_run: world.dryRun,
        commands,
        expires: '2026-12-14T17:00:30Z',
      }
      return answer(path, request, world.refusesRequest)
    }
    if (path === '/power/confirm') {
      const outcome = {
        action: 'restart_service',
        dry_run: world.dryRun,
        commands: ['systemctl restart tetera.service'],
        output: [],
      }
      return answer(path, outcome, world.refusesConfirm)
    }
    return response(answers.notFound as Recorded)
  })
  const state = shallowRef<ConnectionState>('online')
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** What each change and power call sent, in order: its path and its body. */
  const sent = () =>
    asked
      .filter((one) => one.startsWith('POST '))
      .map((one) => {
        const [, path, ...rest] = one.split(' ')
        return [path, JSON.parse(rest.join(' ')) as unknown] as const
      })
  return { world, asked, api, state, fake, provide, sent, tellChanged, viewed }
}
