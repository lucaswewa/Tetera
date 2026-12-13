// The `workspace` Thing by hand (P4.10a″): a dataset's annotations as the server keeps them, by
// frame, which the test changes; each read, save and measure answered from them as they were when
// asked, held until let go, or refused in the server's words; and its `changed` event, told by the server as a save
// ends, or by the test. The description is the one recorded.
import { shallowRef } from 'vue'
import { API } from '../src/api/client'
import { CONNECTION, type ConnectionState } from '../src/api/connection'
import { SOCKETS } from '../src/api/sockets'
import type { Measured } from '../src/features/annotations/measurements'
import { measures, type Shape } from '../src/features/annotations/shapes'
import answers from './answers.json'
import { answering, response, type Recorded } from './fetch'
import { eventOf, fakeSockets } from './sockets'
import things from './things.json'

const json = (body: unknown, status = 200): Recorded => ({ status, type: 'application/json', body })

/** A frame's annotations, as the server answers with them. */
const annotated = (frame: number, shapes: readonly Shape[]) => ({
  frame,
  artifact: `shapes-${frame}`,
  saved: '2026-12-13T09:05:07Z',
  shapes,
})

/** What the server measures of `shape`: its length and area at a pixel of 0.5 µm, and a channel's
 * intensity of 10 over its area, or of its points' count; a table's count, of its label's length. */
export function measuredOf({ at, label }: Shape, table: string | null): Measured {
  const m = measures(at, 0.5)
  const pixels = Math.round(m.areaPx ?? 1)
  return {
    length_px: m.lengthPx,
    length_um: m.lengthUm,
    area_px: m.areaPx,
    area_um2: m.areaUm2,
    pixels,
    intensity: [{ mean: 10, std: 1.5, min: 4, max: 20 }],
    count: table === null ? null : (label ?? '').length,
  }
}

export function workspaceWorld() {
  const asked: { path: string; input: Record<string, unknown>; signal: AbortSignal }[] = []
  /** Each held answer's release, in the order asked. */
  const held: { path: string; go: () => void }[] = []
  const world = {
    /** Each dataset's shapes by frame, as kept. */
    kept: {} as Record<string, Record<number, Shape[]>>,
    /** Why the action at a path is refused, if it is. */
    refuses: {} as Record<string, string>,
    /** The paths whose answers wait until let go. */
    holding: new Set<string>(),
    /** Whether a save tells of itself, as the server's does. */
    tells: true,
    /** What a measure answers of each shape. */
    measure: measuredOf,
  }
  const fake = fakeSockets()
  /** The server tells that frame `frame` of `dataset` changed. */
  const tell = (dataset: string, frame: number) =>
    fake.last('workspace').tell(eventOf('changed', { dataset, frame }))
  const { api } = answering(async (request) => {
    const path = new URL(request.url).pathname
    if (path === '/thing_descriptions/') return response(json(things.descriptions))
    const input = JSON.parse(await request.text()) as Record<string, unknown>
    asked.push({ path, input, signal: request.signal })
    const dataset = input.dataset as string
    const frame = input.frame as number
    const shapes = input.shapes as Shape[]
    let output: unknown
    const detail = world.refuses[path]
    if (detail !== undefined) {
      // Refused as the server refuses.
    } else if (path === '/workspace/annotations') {
      const frames = Object.entries(world.kept[dataset] ?? {})
      output = frames.map(([n, kept]) => annotated(Number(n), kept))
    } else if (path === '/workspace/save_annotations') {
      const kept = (world.kept[dataset] ??= {})
      if (shapes.length === 0) delete kept[frame]
      else kept[frame] = shapes
      output = shapes.length === 0 ? null : annotated(frame, shapes)
      if (world.tells) tell(dataset, frame)
    } else if (path === '/workspace/measure') {
      output = shapes.map((shape) => world.measure(shape, (input.table as string | null) ?? null))
    } else {
      return response(answers.notFound as Recorded)
    }
    // Answered as the server was when asked, whenever it is let go.
    if (world.holding.has(path)) await new Promise<void>((go) => held.push({ path, go }))
    if (detail === undefined)
      return response(json({ ...answers.completed.body, action: path, output }, 201))
    const error = { ...answers.failed.body.error, detail }
    return response(json({ ...answers.failed.body, action: path, error }, 201))
  })
  /** Lets go the first answer held of `path`. */
  const release = (path: string) => {
    const k = held.findIndex((one) => one.path === path)
    if (k < 0) throw new Error(`no answer of ${path} is held`)
    held.splice(k, 1)[0]!.go()
  }
  /** The inputs asked of `path`, in turn. */
  const inputs = (path: string) => asked.filter((one) => one.path === path).map((one) => one.input)
  const state = shallowRef<ConnectionState>('online')
  const provide = {
    [CONNECTION as symbol]: { state, start: () => undefined },
    [API as symbol]: api,
    [SOCKETS as symbol]: fake.sockets,
  }
  return { world, api, asked, held, inputs, release, tell, state, fake, provide }
}
