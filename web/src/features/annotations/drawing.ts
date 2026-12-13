/**
 * A frame's shapes as they are drawn (P4.10a′): the tool chosen, the shapes of the frame shown, the
 * one chosen, and the one being drawn, with where the pointer or the crosshair is; kept by frame
 * while the page is open, and as each change ends, for the server to keep (P4.10a″).
 *
 * - **A press** adds a point to the shape being drawn, which is done when it has as many as its
 *   tool takes; a polygon's, when a press is on its first point or it is closed. A press within
 *   `near` of the last point adds nothing, as a double click's second.
 * - **A release** farther than `near` from a line's or a box's first point adds its second: either
 *   is dragged, or made by two presses.
 * - **Closed,** a polygon is ended if its points make one; if not, they are kept.
 * - **The shape made** is labelled with its kind's name and a number, one more than its frame's
 *   shapes drawn so far, and chosen. Points that make no shape are let go.
 * - **A change ends** as a shape is drawn or removed, and as the page says, `settle`: a drag let
 *   go, a nudge once the keys rest, a label once it is left. The frame's shapes are then copied as
 *   they are, `kept`, with the count of its changes so far, which a change that is still going
 *   on has passed.
 * - **The server's shapes,** `load`ed, are the frame's, as they are kept.
 */
import { computed, markRaw, reactive, readonly, ref, shallowRef, watch } from 'vue'
import type { Place, Point, Shape } from './shapes'
import { apart, made, TAKES, type Drawer, type Tool } from './tools'

/** A dataset's frame, from 0. */
export interface Frame {
  readonly dataset: string
  readonly frame: number
}

/** A frame's shapes as its last change ended them, and the count of its changes by then; which
 * of the page's copies they are. */
export interface Kept {
  readonly shapes: readonly Shape[]
  readonly edits: number
  readonly copy: number
}

export interface DrawingOptions {
  /** The frame shown, if one is. */
  of: () => Frame | undefined
  /** A new shape's label, of its kind and its number. */
  name: (kind: Drawer, n: number) => string
}

/** A frame's shapes, and how many have been drawn on it; how many changes it has had, and its
 * shapes as kept. */
interface Sheet {
  readonly where: Frame
  shapes: Shape[]
  drawn: number
  edits: number
  kept: Kept
}

/** How many copies have been kept, of every frame. */
let copies = 0

const keyOf = (where: Frame | undefined) =>
  where === undefined ? undefined : `${where.frame}/${where.dataset}`
/** `shapes` copied, none of them shared, and not to be watched. */
const copied = (shapes: readonly Shape[]): readonly Shape[] =>
  markRaw(JSON.parse(JSON.stringify(shapes)) as Shape[])

export function useDrawing({ of, name }: DrawingOptions) {
  const tool = ref<Tool>('select')
  const sheets = reactive(new Map<string, Sheet>())
  const chosen = ref<number>()
  const draft = shallowRef<readonly Point[]>([])
  /** Where the next point would go: the pointer's place, or the crosshair's. */
  const cursor = shallowRef<Point>()

  /** Frame `where`'s sheet, made if it has none. */
  function sheetOf(where: Frame): Sheet {
    const key = keyOf(where)!
    const had = sheets.get(key)
    if (had !== undefined) return had
    const kept = { shapes: copied([]), edits: 0, copy: ++copies }
    sheets.set(key, { where: { ...where }, shapes: [], drawn: 0, edits: 0, kept })
    return sheets.get(key)!
  }

  watch(
    () => keyOf(of()),
    () => {
      chosen.value = undefined
      draft.value = []
      const where = of()
      if (where !== undefined) sheetOf(where)
    },
    { immediate: true },
  )

  const sheet = computed(() => sheets.get(keyOf(of()) ?? ''))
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
  /** The frame shown's change ends: its shapes are kept as they are, if they have changed. */
  function settle(): void {
    const here = sheet.value
    if (here === undefined || here.kept.edits === here.edits) return
    here.kept = { shapes: copied(here.shapes), edits: here.edits, copy: ++copies }
  }
  function add(place: Place): void {
    const here = sheet.value
    if (here === undefined) return
    here.drawn += 1
    here.edits += 1
    here.shapes.push({ at: place, label: name(place.shape, here.drawn) })
    chosen.value = here.shapes.length - 1
    settle()
  }
  /** Shape `k` at `place`, a change that goes on until it is settled. */
  function put(k: number, place: Place): void {
    const here = sheet.value
    const shape = here?.shapes[k]
    if (shape === undefined) return
    here!.edits += 1
    shape.at = place
  }
  /** Shape `k` labelled `label`, a change that goes on until it is settled. */
  function relabel(k: number, label: string): void {
    const here = sheet.value
    const shape = here?.shapes[k]
    if (shape === undefined) return
    here!.edits += 1
    shape.label = label
  }
  function remove(k: number): void {
    const here = sheet.value
    if (here === undefined || k < 0 || k >= here.shapes.length) return
    here.edits += 1
    here.shapes.splice(k, 1)
    chosen.value = undefined
    settle()
  }
  /** Frame `where`'s shapes, as the server keeps them. Not a change: the frame has no change
   * still to be kept when they are read, nor do they need keeping again. The one chosen stays
   * chosen while there is a shape for it. */
  function load(where: Frame, shapes: readonly Shape[]): void {
    const here = sheetOf(where)
    here.shapes = JSON.parse(JSON.stringify(shapes)) as Shape[]
    here.drawn = Math.max(here.drawn, shapes.length)
    here.kept = { shapes: copied(shapes), edits: here.edits, copy: ++copies }
    if (here === sheet.value && (chosen.value ?? 0) >= shapes.length) chosen.value = undefined
  }
  /** Each frame's shapes as kept, with where it is. */
  const kept = computed(() => [...sheets.values()].map(({ where, kept }) => ({ where, kept })))
  /** The frame shown's, if one is. */
  const shown = computed(() => {
    const here = sheet.value
    return here === undefined ? undefined : { where: here.where, kept: here.kept }
  })
  /** How many changes frame `where` has had, a change still going on among them. */
  const editsOf = (where: Frame) => sheets.get(keyOf(where)!)?.edits ?? 0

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
    kept,
    shown,
    editsOf,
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
    settle,
    load,
    press,
    release,
    close,
    abandon,
  }
}

/** A page's drawing. */
export type Drawing = ReturnType<typeof useDrawing>
