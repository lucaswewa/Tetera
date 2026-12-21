// The settings and Power by hand (P4.11a): the settings as the server views them, read at
// `/settings/settings`; `set_log_filter` and `set_roots` keeping what they are given, as the
// server does, each told as `changed` on the settings' socket once it is open, or refused in the
// server's words; and Power's request and confirmation, a dry run or not, each refusable. And the
// camera's white balance, the preview's defaults and the stage's speed (P4.11a′): each read,
// written, and reset (the balance by `balance_for_light`), each change told on its Thing's socket
// once it is open, as the server observes them; each read, write and reset refusable.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type {
  Balance,
  PreviewDefaults,
  RestartReason,
  SettingsView,
} from '../src/features/settings/settings'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { eventOf, fakeSockets, valueOf } from './sockets'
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

/** The preview's defaults as the server has its own. */
export const freshDefaults = (): PreviewDefaults => ({
  width: 1920,
  height: 1280,
  roi: null,
  quality: 80,
  max_rate: 60,
  white_balance: [1, 1, 1],
  steady: true,
})

/** The white balance the camera starts with, and the one it makes for the light now. */
export const STARTED_BALANCE: Balance = { red: 1.0361588, green: 1, blue: 2.2527486 }
export const LIGHT_BALANCE: Balance = { red: 0.812, green: 1, blue: 1.438 }

/** The stage's own speed, µm/s. */
export const OWN_SPEED = 5_000

/** The properties the sections read and write, by path: their Thing, their name, and the
 * world's part that holds them. */
const PROPERTIES = {
  '/camera/white_balance': ['camera', 'white_balance', 'balance'],
  '/preview/defaults': ['preview', 'defaults', 'defaults'],
  '/stage/speed': ['stage', 'speed', 'speed'],
} as const

/** The resets, by path: their property's path, and what they make it. */
const RESETS = {
  '/camera/balance_for_light': '/camera/white_balance',
  '/preview/defaults/reset': '/preview/defaults',
  '/stage/speed/reset': '/stage/speed',
} as const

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
    /** Whether the instrument is the simulator: the server describes the simulation Thing. */
    simulated: true,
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
    /** Whether the server goes as a confirmation is read, before it answers. */
    confirmGone: false,
    balance: { ...STARTED_BALANCE } as Balance,
    defaults: freshDefaults(),
    speed: OWN_SPEED,
    /** Why a property can't be read, by its path, if it can't. */
    unreadProperty: {} as Partial<Record<keyof typeof PROPERTIES, string>>,
    /** Why the next write of a property is refused, by its path, if it is. */
    refusingWrite: {} as Partial<Record<keyof typeof PROPERTIES, string>>,
    /** Why the next reset is refused, by its path, if it is. */
    refusingReset: {} as Partial<Record<keyof typeof RESETS, string>>,
    /** What a reset's answer waits for, if anything. */
    resetAfter: undefined as Promise<void> | undefined,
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
  /** Property `path` as the world has it now, told on its Thing's socket if it is open. */
  const tellProperty = (path: keyof typeof PROPERTIES) => {
    const [thing, name, part] = PROPERTIES[path]
    const socket = fake.opened.findLast((one) => one.url.endsWith(`/${thing}/ws`))
    socket?.tell(valueOf(name, structuredClone(world[part])))
  }
  /** What resetting property `path` makes it. */
  const resetTo = (path: keyof typeof PROPERTIES) => {
    if (path === '/camera/white_balance') world.balance = { ...LIGHT_BALANCE }
    else if (path === '/preview/defaults') world.defaults = freshDefaults()
    else world.speed = OWN_SPEED
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'GET' ? '' : await request.text()
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') {
      const { simulation, ...rest } = things.descriptions
      return response(json(world.simulated ? { ...rest, simulation } : rest))
    }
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
    if (path in PROPERTIES) {
      const property = path as keyof typeof PROPERTIES
      const part = PROPERTIES[property][2]
      if (request.method === 'GET') {
        const why = world.unreadProperty[property]
        if (why !== undefined)
          return response(json({ detail: why, status: 500, title: 'Internal' }, 500))
        return response(json(world[part]))
      }
      const refusal = world.refusingWrite[property]
      delete world.refusingWrite[property]
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      Object.assign(world, { [part]: JSON.parse(body) as unknown })
      tellProperty(property)
      return response({ status: 201, type: 'application/json', body: null })
    }
    if (path in RESETS && request.method === 'POST') {
      await world.resetAfter
      const reset = path as keyof typeof RESETS
      const refusal = world.refusingReset[reset]
      delete world.refusingReset[reset]
      const action = reset === '/camera/balance_for_light'
      if (refusal !== undefined)
        return action
          ? answer(path, null, refusal)
          : response(json({ detail: refusal, status: 500, title: 'Internal' }, 500))
      resetTo(RESETS[reset])
      tellProperty(RESETS[reset])
      return action ? answer(path, structuredClone(world.balance)) : response(json(null))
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
      if (world.confirmGone) throw new TypeError('Failed to fetch')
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
  /** What each change and power call sent, in order: its path and its body. */
  const sent = () =>
    asked
      .filter((one) => one.startsWith('POST '))
      .map((one) => {
        const [, path, ...rest] = one.split(' ')
        const text = rest.join(' ')
        return [path, text === '' ? null : (JSON.parse(text) as unknown)] as const
      })
  /** What each property write sent, in order: its path and its value. */
  const written = () =>
    asked
      .filter((one) => one.startsWith('PUT '))
      .map((one) => {
        const [, path, ...rest] = one.split(' ')
        return [path, JSON.parse(rest.join(' ')) as unknown] as const
      })
  return {
    world,
    asked,
    api,
    state,
    fake,
    provide,
    sent,
    written,
    tellChanged,
    tellProperty,
    viewed,
    restarts,
  }
}
