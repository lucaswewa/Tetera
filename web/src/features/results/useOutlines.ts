// The outlines chosen to lie over a frame (P4.10b), read from their files, each once while it is
// asked for; and the one chosen of them by a click on the picture, or by its label, a row of its
// run's table (P4.10b′).
import { computed, onScopeDispose, ref, shallowReactive, watch } from 'vue'
import type { Api } from '../../api/client'
import { datasetFile } from '../../api/media'
import { readOutlines, under, type Outline, type Outlines, type Point } from './outlines'

/** An annotations artifact asked for: its id, its name, and its file. */
export interface Asked {
  readonly artifact: string
  readonly name: string
  readonly dataset: string
  readonly path: string
}

/** One read: the artifact's id and name, and its outlines. */
export interface Read {
  readonly artifact: string
  readonly name: string
  readonly outlines: Outlines
}

/** The one chosen: its artifact, and its index there. */
export interface Chosen {
  readonly artifact: string
  readonly index: number
}

/** How near, CSS pixels, a click is to an outline that doesn't close for it to choose it. */
export const NEAR = 4

const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

/** The outlines of each of `asked`, read in its order, and the one chosen. */
export function useOutlines(api: Api, asked: () => readonly Asked[]) {
  const had = shallowReactive(new Map<string, Outlines>())
  const reading = new Map<string, AbortController>()
  /** Why one couldn't be read, the last that couldn't. */
  const unread = ref<string>()
  const chosen = ref<Chosen>()

  function read(one: Asked) {
    const stop = new AbortController()
    reading.set(one.artifact, stop)
    datasetFile(api, one.dataset, one.path, { signal: stop.signal })
      .then(async (blob) => readOutlines(JSON.parse(await blob.text())))
      .then(
        (outlines) => {
          if (!stop.signal.aborted) had.set(one.artifact, outlines)
        },
        (e: unknown) => {
          if (!stop.signal.aborted) unread.value = why(e)
        },
      )
      .finally(() => reading.get(one.artifact) === stop && reading.delete(one.artifact))
  }

  watch(
    () => asked().map(({ artifact }) => artifact),
    (now) => {
      // Only those asked for are kept: a frame of thousands of outlines is some megabytes.
      for (const [artifact, stop] of reading) {
        if (now.includes(artifact)) continue
        stop.abort()
        reading.delete(artifact)
      }
      for (const artifact of had.keys()) if (!now.includes(artifact)) had.delete(artifact)
      unread.value = undefined
      for (const one of asked()) if (!had.has(one.artifact) && !reading.has(one.artifact)) read(one)
    },
    { immediate: true },
  )
  onScopeDispose(() => reading.forEach((stop) => stop.abort()))

  const shown = computed(() =>
    asked().flatMap(({ artifact, name }): Read[] => {
      const outlines = had.get(artifact)
      return outlines === undefined ? [] : [{ artifact, name, outlines }]
    }),
  )

  /** Chooses the outline under `at`, a pixel of the frame drawn `scale` CSS pixels to one: the
   * top one, of the last set that has one there; or none. */
  function pick(at: { x: number; y: number }, scale: number) {
    const point: Point = [at.x, at.y]
    for (const { artifact, outlines } of [...shown.value].reverse()) {
      const index = under(outlines.outlines, point, NEAR / scale)
      if (index === undefined) continue
      chosen.value = { artifact, index }
      return
    }
    chosen.value = undefined
  }

  /** Chooses the outline of `artifact`'s labelled `label`, the first if several are, and gives
   * it; or chooses none, if it has none, or isn't shown. */
  function choose(artifact: string, label: string): Outline | undefined {
    const all = had.get(artifact)?.outlines ?? []
    const index = all.findIndex((one) => one.label === label)
    chosen.value = index < 0 ? undefined : { artifact, index }
    return all[index]
  }

  /** The one chosen, if it is of those shown. */
  const choice = computed(() =>
    shown.value.some(({ artifact }) => artifact === chosen.value?.artifact)
      ? chosen.value
      : undefined,
  )
  /** The one chosen's label. */
  const label = computed(() => {
    const now = choice.value
    if (now === undefined) return undefined
    return had.get(now.artifact)?.outlines[now.index]?.label
  })

  return { shown, unread, chosen: choice, label, pick, choose }
}
