// Covers: src/api/, test/media.json, test/things.json
// The routes beside the Things', and the Things' descriptions, against a real server (P4.03a′,
// ADR-0039): typed by hand, so held here to what the server answers. The server keeps its log
// in files, and has the fixture extension installed, whose workflow makes a pyramid and a
// volume as `test/media.json` says; with a frame captured, each route is called through the
// client, as typed, and its refusals are the ones the unit tests were given.

import { expect, test } from '@playwright/test'
import { act } from '../src/api/actions.ts'
import { Api } from '../src/api/client.ts'
import { ApiError } from '../src/api/errors.ts'
import {
  brick,
  datasetFile,
  dzi,
  dziPath,
  logFile,
  readDzi,
  slice,
  slicePath,
  thumbnail,
  tile,
  volumeMeta,
  type Voxels,
} from '../src/api/media.ts'
import { descriptions, formFor, type Affordance } from '../src/api/things.ts'
import media from '../test/media.json' with { type: 'json' }
import things from '../test/things.json' with { type: 'json' }
import { installFixture } from './extension.ts'
import { removeServer, startServer, type Server } from './server.ts'

test.describe.configure({ mode: 'serial' })

let server: Server | undefined
let api: Api
/** What the spec made: a dataset of one frame, a pyramid and a volume kept with it. */
const made = { dataset: '', pyramid: '', volume: '' }

/** What `promise` fails with, as an `ApiError`. */
async function failure(promise: Promise<unknown>): Promise<ApiError> {
  const error = await promise.then(
    () => undefined,
    (e: unknown) => e,
  )
  expect(error).toBeInstanceOf(ApiError)
  return error as ApiError
}

/** How long a job may take: a capture switches the camera to its mode and back, seconds, and
 * the stress run starts many servers side by side. */
const JOB_MS = 60_000

/** Job `id` once it has ended: it must have succeeded. */
async function ended(id: string) {
  let job: Awaited<ReturnType<typeof act<'/jobs/get'>>> | undefined
  await expect
    .poll(
      async () => {
        job = await act(api, '/jobs/get', { id })
        return job.state
      },
      { timeout: JOB_MS },
    )
    .toMatch(/^(succeeded|failed|cancelled)$/)
  expect(job?.state, JSON.stringify(job?.error)).toBe('succeeded')
  return job
}

/** What the fixture's workflow keeps, as `act` asks it: the artifact's id. */
async function keep(act_: Record<string, unknown>): Promise<string> {
  const started = await act(api, '/workflows/run', {
    workflow: 'fixture.keeps',
    parameters: { acts: [act_] },
  })
  const job = await ended(started.id)
  const kept = (job?.result as { result?: string[] } | null)?.result?.[0]
  expect(kept, 'the workflow keeps an artifact').toEqual(expect.any(String))
  return kept ?? ''
}

/** `recorded`'s refusal, as the client gives it. */
async function refusedAs(promise: Promise<unknown>, recorded: { status: number; body: string }) {
  const error = await failure(promise)
  expect([error.kind, error.status, error.message]).toEqual([
    'refused',
    recorded.status,
    recorded.body,
  ])
}

const hex = (bytes: ArrayBuffer) =>
  Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, '0')).join('')

/** Every voxel of `voxels` is the fixture's, `x + 2y + 3z` modulo 256, from its corner. */
function fixtures(voxels: Voxels) {
  const [w, h, d] = voxels.header.size
  const [x0, y0, z0] = voxels.header.at
  const wrong: string[] = []
  for (let z = 0; z < d; z++) {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const want = (x0 + x + 2 * (y0 + y) + 3 * (z0 + z)) % 256
        const have = voxels.samples[(z * h + y) * w + x]
        if (have !== want) wrong.push(`(${x0 + x}, ${y0 + y}, ${z0 + z}): ${have}, not ${want}`)
      }
    }
  }
  return wrong.slice(0, 5)
}

test.beforeAll(async () => {
  // Two starts, a capture and two workflows, each waited for within its own limit.
  test.setTimeout(240_000)
  // Installed, then loaded at the next start, as any extension is.
  const first = await startServer({ log: true })
  try {
    await installFixture(first.url)
  } finally {
    expect(await first.stop(), 'the server stops when asked').toBe(0)
  }
  server = await startServer({ folder: first.folder })
  api = new Api(server.url)
  await act(api, '/datasets/create_project', { name: 'media' })
  await act(api, '/camera/start_streaming', {})
  const captured = await act(api, '/capture/capture', {
    project: 'media',
    name: 'one',
    kind: { kind: 'single' },
  })
  const job = await ended(captured.id)
  await act(api, '/camera/stop_streaming', {})
  made.dataset = (job?.result as { dataset: { id: string } }).dataset.id
  made.pyramid = await keep({ regions: { ...media.pyramid, dataset: made.dataset } })
  made.volume = await keep({ planes: { ...media.volume, dataset: made.dataset } })
})

test.afterAll(async () => {
  if (server === undefined) return
  expect(await server.stop(), 'the server stops when asked').toBe(0)
  await removeServer(server)
})

test("a dataset's thumbnail and files, as its files list them", async () => {
  const shown = await thumbnail(api, made.dataset)
  expect(shown.type).toBe('image/jpeg')
  expect(hex(await shown.slice(0, 2).arrayBuffer())).toBe('ffd8')
  const listed = await act(api, '/datasets/get', { id: made.dataset })
  const files = listed.files.filter((file) => file.kind !== 'ome-zarr')
  // Its own files, and the artifacts kept with it, each in a folder of its own.
  const paths = files.map((file) => file.path)
  expect(paths).toEqual(expect.arrayContaining(['metadata.json', 'thumbnail.jpg']))
  expect(paths.filter((path) => /^artifacts\/[^/]+\/artifact\.json$/.test(path))).toHaveLength(2)
  for (const file of files) {
    expect((await datasetFile(api, made.dataset, file.path)).size, file.path).toBe(file.bytes)
  }
  // A file in the OME-Zarr folder they list; the folder itself is refused.
  const zarr = await datasetFile(api, made.dataset, 'image.ome.zarr/zarr.json')
  expect(JSON.parse(await zarr.text())).toHaveProperty('zarr_format', 3)
  expect((await failure(datasetFile(api, made.dataset, 'image.ome.zarr'))).status).toBe(404)
  await refusedAs(thumbnail(api, 'nothing'), media.noDataset)
})

test("a pyramid's DZI file and its tiles, to the picture's edge", async () => {
  const text = await api.get(dziPath(made.pyramid), (response) => response.text())
  expect(text, 'the DZI file the unit tests were given').toBe(media.dzi.body)
  const read = await dzi(api, made.pyramid)
  expect(read).toEqual(readDzi(media.dzi.body))
  // Deep Zoom's top level is the picture itself: 600 × 400 in tiles of 256, 3 × 2.
  const top = Math.ceil(Math.log2(Math.max(read.width, read.height)))
  for (const at of [
    [0, 0],
    [2, 1],
  ] as [number, number][]) {
    const got = await tile(api, made.pyramid, top, at, { gamma: 2 })
    expect([got.type, hex(await got.slice(0, 2).arrayBuffer())]).toEqual(['image/jpeg', 'ffd8'])
  }
  const past = await failure(tile(api, made.pyramid, top, [3, 0]))
  expect([past.kind, past.status]).toEqual(['refused', 404])
  await refusedAs(dzi(api, made.pyramid, { white: 0 }), media.badLook)
  await refusedAs(dzi(api, 'nothing'), media.noArtifact)
})

test("a volume's metadata, slices and bricks, their header and every voxel", async () => {
  expect(await volumeMeta(api, made.volume)).toEqual({ ...media.meta.body, id: made.volume })
  for (const recorded of [media.rawSlice, media.lookSlice]) {
    const asked = recorded.asked as Parameters<typeof slicePath>[1]
    const bytes = await api.get(slicePath(made.volume, asked), (r) => r.arrayBuffer())
    expect(bytes.byteLength).toBe(recorded.bytes)
    expect(hex(bytes.slice(0, 64)), 'the header the unit tests were given').toBe(recorded.header)
  }
  const raw = await slice(api, made.volume, { axis: 'x', at: 5, raw: true })
  expect(raw.samples).toBeInstanceOf(Uint16Array)
  expect(fixtures(raw)).toEqual([])
  // Through the look, the fixture's 16-bit samples, at most 120, show as 8 bits near black.
  const looked = await slice(api, made.volume, { axis: 'z', at: 3 })
  expect([looked.samples.constructor, looked.samples.length]).toEqual([Uint8Array, 1200])
  const boxed = await brick(api, made.volume, { x: 2, w: 10, raw: true })
  expect([boxed.header.at, boxed.header.size]).toEqual([
    [2, 0, 0],
    [10, 30, 20],
  ])
  expect(fixtures(boxed)).toEqual([])
  // A box past the volume's edge is cut there.
  const cut = await brick(api, made.volume, { x: 35, y: 25, z: 15, w: 10, h: 10, d: 10, raw: true })
  expect(cut.header.size).toEqual([5, 5, 5])
  expect(fixtures(cut)).toEqual([])
  await refusedAs(slice(api, made.volume, { axis: 'z', at: 99 }), media.pastEdge)
  await refusedAs(volumeMeta(api, 'nothing'), media.noArtifact)
})

test("the log's files, JSON lines", async () => {
  const files = await api.read('/logs/files')
  expect(files.map((file) => file.name)).toContain('tetera.log')
  const lines = (await logFile(api, 'tetera.log')).trimEnd().split('\n')
  expect(lines.length).toBeGreaterThan(0)
  for (const line of lines) expect(() => JSON.parse(line) as unknown, line).not.toThrow()
  await refusedAs(logFile(api, 'nothing'), media.noLogFile)
})

/** `value` with each socket's origin, the server's own host and port, as one. */
const sockets = (value: unknown): unknown =>
  JSON.parse(JSON.stringify(value).replace(/\b(wss?):\/\/[^/"]+/g, '$1://server'))

test("the Things' descriptions, as the page reads them", async () => {
  const read = await descriptions(api)
  expect(Object.keys(read)).toHaveLength(20)
  // The recorded ones are still the server's, as far as they were kept.
  for (const [name, recorded] of Object.entries(things.descriptions)) {
    const now = read[name]
    for (const group of ['properties', 'actions'] as const) {
      for (const [affordance, kept] of Object.entries(recorded[group])) {
        const have = now?.[group]?.[affordance] as Record<string, unknown> | undefined
        const trimmed = Object.fromEntries(Object.keys(kept).map((key) => [key, have?.[key]]))
        expect(sockets(trimmed), `${name}.${group}.${affordance}`).toEqual(sockets(kept))
      }
    }
  }
  // Every property can be read, but one only written, and every action started, by its form.
  for (const [name, thing] of Object.entries(read)) {
    expect(thing.title, name).toEqual(expect.any(String))
    const lacking = (affordances: Record<string, Affordance> | undefined, op: string) =>
      Object.entries(affordances ?? {}).filter(([, a]) => formFor(a, op) === undefined)
    expect(lacking(thing.properties, 'readproperty'), name).toEqual([])
    expect(lacking(thing.actions, 'invokeaction'), name).toEqual([])
  }
})
