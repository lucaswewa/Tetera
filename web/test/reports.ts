// The `reports` Thing by hand (P4.10d‴): its templates, Tetera's own, read from the file the server
// ships, and those saved, which the test changes; each answered as the server gives it, held until
// let go, or refused in the server's words; saved, as the server refuses it, or kept; and deleted.
// The descriptions are the ones recorded.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { Listed } from '../src/features/reports/library'
import type { Template } from '../src/features/reports/template'
import STOCK from '../../crates/tetera-api/src/reports/stock.json'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** Tetera's own templates, as the server ships them, in its order. */
export const STOCK_TEMPLATES = STOCK as Template[]

/** A template of the user's, saved at `changed`. */
export const savedOf = (template: Template, changed = '2026-12-14T09:05:07Z') => ({
  template,
  listed: {
    name: template.name,
    summary: template.summary,
    stock: false,
    created: changed,
    changed,
  } as Listed,
})

export function reportsWorld() {
  const asked: string[] = []
  const world = {
    /** The templates: Tetera's own in the server's order, then any saved. */
    templates: STOCK_TEMPLATES.map((template) => ({
      template,
      listed: { name: template.name, summary: template.summary, stock: true } as Listed,
    })),
    /** Why a template can't be read, by its name, if it can't. */
    refuses: {} as Record<string, string>,
    /** What a template's answer waits for, by its name, if for anything. */
    slow: {} as Record<string, Promise<void>>,
    /** Why saving or deleting is refused, if it is: else as the server refuses a stock name. */
    refusesSaving: undefined as string | undefined,
    /** What a save's answer waits for, if anything. */
    saveAfter: undefined as Promise<void> | undefined,
  }
  /** An action's answer: its output, or its refusal in the server's words. */
  const answer = (path: string, output: unknown, detail?: string) => {
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  }
  const named = (name: string) => world.templates.findIndex(({ listed }) => listed.name === name)
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    const body = request.method === 'POST' ? await request.text() : ''
    asked.push(body === '' ? `${request.method} ${path}` : `${request.method} ${path} ${body}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/reports/templates')
      return response(json(world.templates.map(({ listed }) => listed)))
    if (path === '/reports/save_template') {
      const { template } = JSON.parse(body) as { template: Template }
      await world.saveAfter
      const at = named(template.name)
      const why =
        world.refusesSaving ??
        (world.templates[at]?.listed.stock
          ? `invalid_argument: template "${template.name}" is Tetera's own: save yours under another name`
          : undefined)
      if (why !== undefined) return answer(path, null, why)
      const saved = savedOf(template)
      if (at === -1) world.templates.push(saved)
      else world.templates[at] = saved
      return answer(path, saved.listed)
    }
    if (path === '/reports/delete_template') {
      const { name } = JSON.parse(body) as { name: string }
      const why =
        world.refusesSaving ??
        (world.templates[named(name)]?.listed.stock
          ? `invalid_argument: template "${name}" is Tetera's own, and stays`
          : undefined)
      if (why !== undefined) return answer(path, null, why)
      world.templates.splice(named(name), 1)
      return answer(path, null)
    }
    if (path !== '/reports/get_template') return response(answers.notFound as Recorded)
    const { name } = JSON.parse(body) as { name: string }
    await world.slow[name]
    const found = world.templates[named(name)]
    const detail =
      world.refuses[name] ?? (found ? undefined : `not_found: no template named "${name}"`)
    return answer(path, found?.template, detail)
  })
  const state = shallowRef<ConnectionState>('online')
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** The templates asked for, by name. */
  const opened = () =>
    asked
      .filter((one) => one.startsWith('POST /reports/get_template '))
      .map((one) => (JSON.parse(one.slice(27)) as { name: string }).name)
  /** The templates saved, each as it was sent. */
  const saved = () =>
    asked
      .filter((one) => one.startsWith('POST /reports/save_template '))
      .map((one) => (JSON.parse(one.slice(28)) as { template: Template }).template)
  return { world, asked, api, state, fake, provide, opened, saved }
}
