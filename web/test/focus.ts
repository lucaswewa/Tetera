// Autofocus by hand (P4.07b′): `autofocus.autofocus` taken as a hardware job, each request kept,
// or refused in the server's words; `jobs.cancel` too; and what its panel follows, the active jobs,
// the last search and the objective fitted, which the test has their sockets tell. The searches
// are shaped as a server gives them, and the descriptions are those recorded.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { Autofocus } from '../src/features/focus/curve'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { job } from './jobs'
import { CATALOGUE } from './optics'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** A search from 1007 µm: a coarse sweep by 2 µm whose peak is at 1003, and a fine one about it by
 * 1 µm, back over the same z, whose peak, at 1002.2, is the focus. */
export function search(given: Partial<Autofocus['focus']> = {}): Autofocus {
  const sharp = (z: number) => 0.2 + 0.8 / (1 + ((z - 1_002.2) / 2) ** 2)
  const sweep = (name: 'coarse' | 'fine', zs: number[]) =>
    zs.map((z) => ({ z, value: sharp(z), sweep: name }))
  return {
    focus: {
      z: 1_002.2,
      why_not: null,
      start: 1_007,
      depth_of_field: 3.4,
      contrast: 1.8,
      curve: [
        ...sweep('coarse', [997, 999, 1_001, 1_003, 1_005, 1_007, 1_009, 1_011, 1_013]),
        ...sweep('fine', [1_001, 1_002, 1_003, 1_004, 1_005]),
      ],
      ...given,
    },
    measure: 'normalised_variance',
    objective: '20x',
    seconds: 9.1,
  }
}

/** One over bare glass: flat, so only the coarse sweep. */
export function flat(): Autofocus {
  const curve = [996, 998, 1_000, 1_002, 1_004].map((z, i) => ({
    z,
    value: 0.5 + 0.001 * (i % 2),
    sweep: 'coarse' as const,
  }))
  return search({ z: null, why_not: 'the curve is flat', start: 1_000, contrast: 0.002, curve })
}

/** An autofocus job, running unless told. */
export const focusJob = (given: Parameters<typeof job>[0] = {}) =>
  job({ id: 'f1', name: 'autofocus', progress: 0.2, message: 'coarse sweep', ...given })

/** A server that takes autofocuses, each call kept in `asked` and each request in `started`; and
 * the world the app's stores need, to `provide`. */
export function focusWorld() {
  const asked: string[] = []
  const started: unknown[] = []
  const world = {
    last: null as Autofocus | null,
    active: [] as ReturnType<typeof job>[],
    /** Why the action at a path is refused, if it is. */
    refuses: {} as Record<string, string>,
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    asked.push(`${request.method} ${path}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/autofocus/last') return response(json(world.last))
    if (path === '/jobs/active') return response(json(world.active))
    if (path === '/objective/current') return response(json(CATALOGUE[2]))
    if (path === '/autofocus/autofocus' || path === '/jobs/cancel') {
      started.push(await request.json())
      const why = world.refuses[path]
      const made = { ...answers.completed.body, action: path, output: focusJob() }
      if (why === undefined) return response(json(made, 201))
      const error = { ...answers.failed.body.error, detail: why }
      return response(json({ ...answers.failed.body, action: path, error }, 201))
    }
    return response(answers.notFound as Recorded)
  })
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: {
      state: shallowRef<ConnectionState>('online'),
      start: () => undefined,
    },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** `thing`'s socket tells `property`, `value`. */
  const tell = (thing: string, property: string, value: unknown) =>
    fake.last(thing).tell(valueOf(property, value))
  return { world, asked, started, fake, provide, tell }
}
