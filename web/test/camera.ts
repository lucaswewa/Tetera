// The camera Thing by hand (P4.05a′): whether it streams, which the test sets and its socket
// tells, and `start_streaming` and `stop_streaming` answered from it, the descriptions recorded;
// and the app's world around it, a connection the test sets and sockets it answers. The preview
// Thing's statistics region is written to it, each value kept, or refused in its words; its
// statistics are told by its socket (P4.05b′). The camera's capabilities, configuration and
// white balance are read from it, as a server gave them, and its settings written to it, each
// kept, or refused in its words (P4.06a); its ROI among them, and its capabilities a test's to
// change (P4.06a′). The objective fitted, the calibration for it and the jobs, each a test's to
// set, read and told by their sockets, for the live view's µm (P4.06c′); and the stage's `move_by`,
// each kept, or refused in its words (P4.06c″).
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { fakeSockets, valueOf } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** The virtual camera's capabilities, as a server gave them (P4.06a), with its ROI and its
 * modes' pixels (P4.06a′). */
export const CAPABILITIES = {
  model: 'Tetera virtual MIChrome 20',
  pattern: 'RGGB',
  modes: [
    {
      id: 0,
      name: 'full',
      width: 912,
      height: 608,
      bit_depths: [12, 8],
      max_fps: 14.49,
      max_fps_16: 7.24,
      pixel_um: 2.4,
    },
    {
      id: 1,
      name: 'binned 2 × 2',
      width: 456,
      height: 304,
      bit_depths: [12, 8],
      max_fps: 53.14,
      max_fps_16: 26.57,
      pixel_um: 4.8,
    },
    {
      id: 2,
      name: 'binned 3 × 3',
      width: 304,
      height: 202,
      bit_depths: [12, 8],
      max_fps: 67.26,
      max_fps_16: 33.87,
      pixel_um: 7.199999999999999,
    },
  ],
  binnings: [] as { x: number; y: number }[],
  roi_step: [2, 2] as [number, number] | null,
  exposure_ms: { min: 0.1, max: 10_000 },
  gain: { min: 1, max: 16 },
  triggers: ['free_run', 'software'],
}

/** The MIChrome 20's capabilities, as the server gave them through its driver on this link
 * (P5.03c″): 8 or 16 bits, no binning of the HAL's, the SDK's float limits. */
export const MICHROME_20 = {
  model: 'Tucsen MIChrome 20',
  pattern: 'RGGB',
  modes: [
    {
      id: 0,
      name: 'full',
      width: 5472,
      height: 3648,
      bit_depths: [8, 16],
      max_fps: 7.077228407870139,
      max_fps_16: 3.5386142039350696,
      pixel_um: 2.4,
    },
    {
      id: 1,
      name: 'binned 2 × 2',
      width: 2736,
      height: 1824,
      bit_depths: [8, 16],
      max_fps: 28.32975966508253,
      max_fps_16: 14.164879832541265,
      pixel_um: 4.8,
    },
    {
      id: 2,
      name: 'binned 3 × 3',
      width: 1824,
      height: 1216,
      bit_depths: [8, 16],
      max_fps: 63.69505567083125,
      max_fps_16: 31.847527835415626,
      pixel_um: 7.199999999999999,
    },
  ],
  binnings: [] as { x: number; y: number }[],
  roi_step: [2, 2] as [number, number] | null,
  exposure_ms: { min: 0.07550000083938357, max: 4398.126720428467 },
  gain: { min: 0, max: 240 },
  triggers: ['free_run'],
}

/** Its configuration at the start, as a server gave it. */
export const CONFIGURED = {
  mode: 1,
  bit_depth: 8,
  binning: { x: 1, y: 1 },
  roi: null,
  exposure: 10,
  gain: 1,
  trigger: 'free_run',
}

/** Two of the catalogue's objectives, as the objective Thing gives them. */
export const OBJECTIVES = {
  '10x': {
    name: '10x',
    model: 'Mitutoyo M Plan Apo 10X',
    magnification: 10,
    numerical_aperture: 0.28,
    working_distance_mm: 33.5,
  },
  '20x': {
    name: '20x',
    model: 'Mitutoyo M Plan Apo 20X',
    magnification: 20,
    numerical_aperture: 0.42,
    working_distance_mm: 20,
  },
}
export type Objective = (typeof OBJECTIVES)['20x']

/** A calibration set for `objective`, its pixel's size measured as `pixel_um`, a sensor pixel at
 * the sample, unbinned, as `calibration.current` gives it; the rest of it trimmed. */
export function calibrationFor(objective: string, pixel_um: number) {
  const turn = (0.6 * Math.PI) / 180
  const [cos, sin] = [Math.cos(turn), Math.sin(turn)]
  return {
    objective,
    version: 1,
    created: '2026-12-12T12:00:00Z',
    darks: [],
    flats: [],
    geometry: {
      pixel_um,
      angle_deg: 0.6,
      camera_to_stage: [
        [pixel_um * cos, -pixel_um * sin],
        [pixel_um * sin, pixel_um * cos],
      ],
      measured: { at: '2026-12-12T12:00:00Z', version: 1, report: null },
    },
    colour: null,
  }
}

/** The camera's settings, each a property of its own, as `PUT /camera/<name>` writes them. */
const SETTINGS = [
  'mode',
  'bit_depth',
  'binning',
  'roi',
  'exposure',
  'gain',
  'config',
  'white_balance',
]

/**
 * A server whose camera streams while `streaming`, each call kept in `asked`; and the world the
 * app's stores need, to `provide`. `refusing` makes the next start or stop refused in its words;
 * `holding` holds their answers, the statistics region's and the settings', until `release`.
 */
export function cameraWorld(streaming = true) {
  const asked: string[] = []
  const world = {
    streaming,
    refusing: undefined as string | undefined,
    holding: false,
    held: [] as (() => void)[],
    /** Each statistics region written, as it came. */
    regions: [] as unknown[],
    /** Why the next statistics region written is refused, if it is. */
    refusingRegion: undefined as string | undefined,
    /** What the camera can do, as `capabilities` gives it. */
    capabilities: structuredClone(CAPABILITIES),
    /** The camera's configuration, as `configured` gives it. */
    config: structuredClone(CONFIGURED) as Record<string, unknown>,
    /** Its white balance. */
    balance: { red: 1.04, green: 1, blue: 2.25 } as Record<string, number>,
    /** Each setting written, as it came: its name and value. */
    written: [] as [string, unknown][],
    /** Why the next write to a setting is refused, by its name, if it is. */
    refusingSetting: {} as Record<string, string>,
    /** The objective fitted, in full; null for none. */
    objective: null as Objective | null,
    /** The calibration set for it, as `calibration.current` gives it; null for none. */
    calibration: null as ReturnType<typeof calibrationFor> | null,
    /** The jobs queued and running, as `jobs.active` gives them. */
    active: [] as { id: string; kind: 'hardware' | 'compute'; name: string; state: string }[],
    /** Each move the stage was asked for, as it came. */
    moves: [] as { dx: number; dy: number; dz: number }[],
    /** Why the next move is refused, if it is. */
    refusingMove: undefined as string | undefined,
  }
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    asked.push(`${request.method} ${path}`)
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    if (path === '/camera/streaming') return response(json(world.streaming))
    if (path === '/camera/capabilities') return response(json(world.capabilities))
    if (path === '/camera/configured') return response(json(world.config))
    if (path === '/camera/white_balance' && request.method === 'GET')
      return response(json(world.balance))
    const setting = path.slice('/camera/'.length)
    if (path.startsWith('/camera/') && SETTINGS.includes(setting) && request.method === 'PUT') {
      const value: unknown = await request.json()
      world.written.push([setting, value])
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      const refusal = world.refusingSetting[setting]
      delete world.refusingSetting[setting]
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      if (setting === 'white_balance') world.balance = value as Record<string, number>
      else if (setting === 'config') world.config = value as Record<string, unknown>
      else world.config = { ...world.config, [setting]: value }
      return response({ status: 201, type: 'application/json', body: null })
    }
    if (path === '/objective/current') return response(json(world.objective))
    if (path === '/calibration/current') return response(json(world.calibration))
    if (path === '/jobs/active') return response(json(world.active))
    if (path === '/stage/move_by') {
      world.moves.push((await request.json()) as (typeof world.moves)[number])
      const refusal = world.refusingMove
      world.refusingMove = undefined
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      return response(json({ ...answers.completed.body, output: null }, 201))
    }
    if (path === '/preview/statistics') return response(json(null))
    if (path === '/preview/statistics_region' && request.method === 'PUT') {
      world.regions.push(await request.json())
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      const refusal = world.refusingRegion
      world.refusingRegion = undefined
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      return response({ status: 201, type: 'application/json', body: null })
    }
    if (path === '/camera/start_streaming' || path === '/camera/stop_streaming') {
      if (world.holding) await new Promise<void>((go) => world.held.push(go))
      const refusal = world.refusing
      world.refusing = undefined
      if (refusal !== undefined) return response(json({ detail: refusal }, 422))
      world.streaming = path === '/camera/start_streaming'
      return response(json({ ...answers.completed.body, output: null }, 201))
    }
    return response(answers.notFound as Recorded)
  })
  const state = shallowRef<ConnectionState>('online')
  const fake = fakeSockets()
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  /** The camera's socket, opened by the server. */
  const socket = () => fake.last('camera')
  /** The preview's socket, opened by the server. */
  const previewSocket = () => fake.last('preview')
  /** The socket tells whether the camera streams, as the server has it now. */
  const tell = () => socket().tell(valueOf('streaming', world.streaming))
  /** The socket tells the camera's configuration, as the server has it now. */
  const tellConfigured = () => socket().tell(valueOf('configured', world.config))
  /** The objective's socket tells the objective fitted, as the server has it now. */
  const tellObjective = () => fake.last('objective').tell(valueOf('current', world.objective))
  /** The jobs' socket tells the jobs queued and running, as the server has them now. */
  const tellActive = () => fake.last('jobs').tell(valueOf('active', world.active))
  /** Lets the held answers go. */
  const release = () => {
    world.holding = false
    for (const go of world.held.splice(0)) go()
  }
  return {
    world,
    asked,
    api,
    state,
    fake,
    provide,
    socket,
    previewSocket,
    tell,
    tellConfigured,
    tellObjective,
    tellActive,
    release,
  }
}
