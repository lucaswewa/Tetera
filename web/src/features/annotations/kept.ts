/**
 * A dataset's shapes as the server keeps them (P4.10a″): the `workspace` Thing's annotations, a
 * frame's replaced as one, read into the drawing and saved from it.
 *
 * - **Read** as the dataset is opened, as the server is back, and as `changed` tells of one of its
 *   frames: one read at a time, and one more after it if told meanwhile. A frame read isn't
 *   loaded while a change of the page's to it is still to be saved, nor if a save of it has ended
 *   since the read was asked, whose answer may be older than the save.
 * - **Saved** as each change ends, the frame's shapes as kept then: one save at a time, then the
 *   next frame whose kept shapes are newer than its last saved. No shapes deletes a frame's.
 * - **Refused,** a save is shown, and tried again after the frame's next change ends, or as the
 *   server is back.
 */
import { computed, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { act } from '../../api/actions'
import type { Api } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useThings } from '../../api/live'
import type { components } from '../../api/schema'
import type { Drawing, Frame } from './drawing'

type Changed = components['schemas']['workspace_changed_data']

/** How the page's shapes stand with the server: being saved, all saved, or one refused. */
export type Standing =
  { readonly state: 'saving' | 'saved' } | { readonly state: 'refused'; readonly why: string }

const keyOf = ({ dataset, frame }: Frame) => `${frame}/${dataset}`
const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

export function useKept(api: Api, drawing: Drawing, dataset: () => string) {
  const things = useThings()
  const connection = useConnection()
  /** Each frame's count of changes as last saved, by its key. */
  const saved = new Map<string, number>()
  /** How many saves of each frame have ended, by its key. */
  const ended = new Map<string, number>()
  const saving = ref(false)
  /** How many saves have ended. */
  const saves = ref(0)
  /** The last save refused, of which frame and count of changes, and why. */
  const refused = shallowRef<{ key: string; edits: number; why: string }>()
  /** Why the shapes can't be read, if they can't. */
  const unread = ref<string>()

  /** Whether a change of the page's to frame `where` is still to be saved. */
  const pending = (where: Frame) => drawing.editsOf(where) > (saved.get(keyOf(where)) ?? 0)

  let reading: { of: string; again: boolean; stop: AbortController } | undefined
  async function read(): Promise<void> {
    const now = dataset()
    if (reading !== undefined && reading.of === now) {
      reading.again = true
      return
    }
    reading?.stop.abort()
    const mine = { of: now, again: false, stop: new AbortController() }
    reading = mine
    do {
      mine.again = false
      const before = new Map(ended)
      try {
        const frames = await act(
          api,
          '/workspace/annotations',
          { dataset: now },
          { signal: mine.stop.signal },
        )
        if (reading !== mine) return
        unread.value = undefined
        const answered = new Map(frames.map((one) => [one.frame, one.shapes]))
        // Each frame the page has, and each the server has: one it no longer has has none.
        const frameNumbers = new Set([
          ...drawing.kept.value
            .filter(({ where }) => where.dataset === now)
            .map((one) => one.where.frame),
          ...answered.keys(),
        ])
        for (const frame of frameNumbers) {
          const where = { dataset: now, frame }
          const key = keyOf(where)
          if (pending(where) || ended.get(key) !== before.get(key)) continue
          drawing.load(where, answered.get(frame) ?? [])
        }
      } catch (e) {
        if (reading !== mine) return
        unread.value = why(e)
      }
    } while (mine.again)
    reading = undefined
  }

  /** Saves each frame whose kept shapes are newer than its last saved, one at a time. */
  async function save(): Promise<void> {
    if (saving.value) return
    saving.value = true
    for (;;) {
      const next = drawing.kept.value.find(({ where, kept }) => {
        const key = keyOf(where)
        const tried = refused.value?.key === key && refused.value.edits === kept.edits
        return kept.edits > (saved.get(key) ?? 0) && !tried
      })
      if (next === undefined) break
      const { where, kept } = next
      const key = keyOf(where)
      try {
        await act(api, '/workspace/save_annotations', { ...where, shapes: [...kept.shapes] })
        saved.set(key, kept.edits)
        ended.set(key, (ended.get(key) ?? 0) + 1)
        saves.value += 1
        if (refused.value?.key === key) refused.value = undefined
      } catch (e) {
        refused.value = { key, edits: kept.edits, why: why(e) }
      }
    }
    saving.value = false
  }

  let leave: (() => void) | undefined
  let gone = false
  void things
    .load()
    .then(() => {
      if (gone) return
      leave = things.thing('workspace')?.onEvent('changed', ({ data }) => {
        if ((data as Changed).dataset === dataset()) void read()
      })
    })
    .catch(() => undefined)
  onScopeDispose(() => {
    gone = true
    leave?.()
    reading?.stop.abort()
    reading = undefined
  })
  watch(dataset, () => void read(), { immediate: true })
  watch(connection.state, (now) => {
    if (now !== 'online') return
    // A save refused as the server went is tried again as it is back.
    refused.value = undefined
    void save()
    void read()
  })
  watch(
    () => drawing.kept.value.map(({ kept }) => kept.edits),
    () => void save(),
  )

  const standing = computed((): Standing | undefined => {
    if (saving.value) return { state: 'saving' }
    if (refused.value !== undefined) return { state: 'refused', why: refused.value.why }
    return saves.value > 0 ? { state: 'saved' } : undefined
  })
  return { standing, unread }
}
