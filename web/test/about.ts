// The system Thing and the licences by hand (P4.11c′): each property as `world` has it, or
// unreadable; the licences' answer, or a refusal in the server's words; each request kept.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import answers from './answers.json'
import { answering, type Recorded } from './fetch'
import { fakeSockets } from './sockets'
import things from './things.json'

/** Where the fake's build says its source is kept. */
export const REPOSITORY = 'https://example.org/tetera'

/** Another, for a build that says another. */
export const ELSEWHERE = 'https://example.org/elsewhere'

/** `body` answered as JSON: a string too, which `response` would send as it is. */
const json = (body: unknown): Recorded => ({
  status: 200,
  type: 'application/json',
  body: JSON.stringify(body),
})

/** A server that built itself from a known commit, on WSL with a GPU, and lists its licences. */
export function aboutWorld() {
  const calls: string[] = []
  const world = {
    properties: {
      version: '0.1.0',
      build: {
        commit: '0123456789abcdef0123456789abcdef01234567',
        committed: '2026-12-15T09:00:00Z',
        repository: REPOSITORY,
      },
      uptime: 3_725,
      platform: {
        os: 'linux',
        kernel: '6.6.87.2-microsoft-standard-WSL2',
        distribution: 'Ubuntu 24.04.3 LTS',
        wsl: 'WSL2 2.6.1.0',
      },
      compute: {
        backend: 'cuda',
        device: 'NVIDIA RTX A2000 12GB',
        memory: 12 * 2 ** 30,
        compute_capability: '8.6',
        driver_cuda: '13.5',
        reason: null,
        sensor: [5472, 3648],
      },
      memory: { total: 32 * 2 ** 30, available: 24 * 2 ** 30 },
      disks: [
        { role: 'data', path: '/data', total: 2 ** 40, free: 2 ** 39 },
        { role: 'scratch', path: '/scratch', total: 2 ** 40, free: 2 ** 38 },
      ],
    } as Record<string, unknown>,
    /** The properties that can't be read now. */
    unreadable: new Set<string>(),
    licences: {
      crates: [
        { name: 'serde', version: '1.0.229', licence: 'MIT OR Apache-2.0' },
        { name: 'teta-wot', version: '0.2.0', licence: 'MIT' },
        { name: 'tokio', version: '1.48.0', licence: 'MIT' },
      ],
      packages: [
        { name: 'vue', version: '3.5.13', licence: 'MIT' },
        { name: 'odd', version: '0.0.1', licence: null },
      ],
      packages_unread: null as string | null,
      notices: '# Third-party notices\n\nlibjpeg-turbo.\n',
    },
    /** Why the next reading of the licences is refused, if it is. */
    refusing: undefined as string | undefined,
  }
  const { api } = answering((request) => {
    const path = new URL(request.url).pathname
    calls.push(`${request.method} ${path}`)
    if (path === '/thing_descriptions/') return json(things.descriptions)
    if (path === '/api/v1/about/licences') {
      const why = world.refusing
      world.refusing = undefined
      return why === undefined
        ? json(world.licences)
        : { status: 500, type: 'text/plain', body: why }
    }
    const property = /^\/system\/(\w+)$/.exec(path)?.[1]
    if (property !== undefined && property in world.properties) {
      if (world.unreadable.has(property)) return answers.notFound as Recorded
      return json(world.properties[property])
    }
    return answers.notFound as Recorded
  })
  const fake = fakeSockets()
  const state = shallowRef<ConnectionState>('online')
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** How many times `path` was asked. */
  const asked = (path: string) => calls.filter((one) => one === `GET ${path}`).length
  return { world, calls, asked, api, fake, provide, state }
}
