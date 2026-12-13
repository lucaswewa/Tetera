/**
 * A frame's shapes as they are drawn (P4.10a′): the tool chosen, the shapes of the frame shown, the
 * one chosen, and the one being drawn, with where the pointer or the crosshair is. The page's
 * own, kept by frame while it is open; the server keeps them from P4.10a″.
 *
 * - **A press** adds a point to the shape being drawn, which is done when it has as many as its
 *   tool takes; a polygon's, when a press is on its first point or it is closed. A press within
 *   `near` of the last point adds nothing, as a double click's second.
 * - **A release** farther than `near` from a line's or a box's first point adds its second: either
 *   is dragged, or made by two presses.
 * - **Closed,** a polygon is ended if its points make one; if not, they are kept.
 * - **The shape made** is labelled with its kind's name and a number, one more than its frame's
 *   shapes drawn so far, and chosen. Points that make no shape are let go.
 */
import { computed, reactive, readonly, ref, shallowRef, watch } from 'vue'
import type { Place, Point, Shape } from './shapes'
import { apart, made, TAKES, type Drawer, type Tool } from './tools'

export interface DrawingOptions {
  /** The frame shown, by a key of its own, if one is. */
  of: () => string | undefined
  /** A new shape's label, of its kind and its number. */
  name: (kind: Drawer, n: number) => string
}

/** A frame's shapes, and how many have been drawn on it. */
interface Sheet {
  shapes: Shape[]
  drawn: number
}

export function useDrawing({ of, name }: DrawingOptions) {
  const tool = ref<Tool>('select')
  const sheets = reactive(new Map<string, Sheet>())
  const chosen = ref<number>()
  const draft = shallowRef<readonly Point[]>([])
  /** Where the next point would go: the pointer's place, or the crosshair's. */
  const cursor = shallowRef<Point>()

  watch(
    of,
    (key) => {
      chosen.value = undefined
      draft.value = []
      if (key !== undefined && !sheets.has(key)) sheets.set(key, { shapes: [], drawn: 0 })
    },
    { immediate: true },
  )

  const sheet = computed(() => {
    const key = of()
    return key === undefined ? undefined : sheets.get(key)
  })
  const shapes = computed((): readonly Shape[] => sheet.value?.shapes ?? [])
  /** The shape being drawn, as it would be with a point at the cursor. */
  const preview = computed(() => {
    const now = tool.value
    const at = cursor.value
    if (now === 'select' || draft.value.length === 0 || at === undefined) return undefined
    return made(now, [...draft.value, at])
  })

  /** Draws with `next`, or chooses; the shape begun is let go. */
  function use(next: Tool): void {
    tool.value = next
    draft.value = []
  }
  /** The next point would go at `point`. */
  function aim(point: Point | undefined): void {
    cursor.value = point
  }
  function choose(k: number | undefined): void {
    chosen.value = k !== undefined && k >= 0 && k < shapes.value.length ? k : undefined
  }
  function add(place: Place): void {
    const here = sheet.value
    if (here === undefined) return
    here.drawn += 1
    here.shapes.push({ at: place, label: name(place.shape, here.drawn) })
    chosen.value = here.shapes.length - 1
  }
  /** Shape `k` at `place`. */
  function put(k: number, place: Place): void {
    const shape = sheet.value?.shapes[k]
    if (shape !== undefined) shape.at = place
  }
  function relabel(k: number, label: string): void {
    const shape = sheet.value?.shapes[k]
    if (shape !== undefined) shape.label = label
  }
  function remove(k: number): void {
    const here = sheet.value
    if (here === undefined || k < 0 || k >= here.shapes.length) return
    here.shapes.splice(k, 1)
    chosen.value = undefined
  }

  function end(kind: Drawer, points: readonly Point[]): void {
    draft.value = []
    const place = made(kind, points)
    if (place !== undefined) add(place)
  }
  /** A point at `point`, `near` being how close a press is to one already there. */
  function press(point: Point, near: number): void {
    const now = tool.value
    if (now === 'select') return
    const points = draft.value
    const first = points[0]
    if (now === 'polygon' && points.length >= 3 && apart(first!, point) <= near) {
      return end(now, points)
    }
    const last = points.at(-1)
    if (last !== undefined && apart(last, point) <= near) return
    const next = [...points, point]
    if (next.length < TAKES[now]) draft.value = next
    else end(now, next)
  }
  function release(point: Point, near: number): void {
    const now = tool.value
    // Either holds one point at most while it is drawn.
    const [first] = draft.value
    if ((now === 'line' || now === 'box') && first !== undefined && apart(first, point) > near) {
      end(now, [first, point])
    }
  }
  /** Ends the polygon being drawn, if its points make one; if not, they are kept. No other tool
   * holds three points while it draws. */
  function close(): void {
    if (made('polygon', draft.value) !== undefined) end('polygon', draft.value)
  }
  function abandon(): void {
    draft.value = []
  }

  return {
    tool: readonly(tool),
    shapes,
    chosen: readonly(chosen),
    draft: readonly(draft),
    cursor: readonly(cursor),
    preview,
    use,
    aim,
    choose,
    add,
    put,
    relabel,
    remove,
    press,
    release,
    close,
    abandon,
  }
}

/** A page's drawing. */
export type Drawing = ReturnType<typeof useDrawing>
