<script setup lang="ts">
// The shapes over the picture (P4.10a′): each drawn where it is in the frame at the picture's zoom,
// its label beside it; the one chosen with a handle at each vertex while choosing; the one being
// drawn dashed, to the pointer or the crosshair.
//
// - **Drawing,** the layer takes the pointer from the picture: a press adds a point, and a drag a
//   line's or a box's second; a double click, or a press on its first point, ends a polygon. The
//   wheel still zooms, about the pointer.
// - **Choosing,** it takes only what lands on a shape or a handle, and the picture is dragged
//   about as ever. A shape is dragged to move it; a handle to move its vertex.
// - **Keys,** given by the picture before it acts on them (`key`): drawing, Space adds a point at
//   the crosshair, the picture's middle, which the arrows move over the picture; Enter ends a
//   polygon; Escape lets go of the shape begun. Choosing, the arrows nudge the shape chosen a
//   frame's pixel, ten with Shift; Delete removes it; Escape chooses none.
// - **A change ends,** for the server to keep it (P4.10a″), as a drag is let go, and nudges once
//   the keys rest half a second.
import { computed, onBeforeUnmount, ref, useTemplateRef, watch } from 'vue'
import type { Drawing } from './drawing'
import { outline, type Place, type Point } from './shapes'
import {
  moved,
  toFrame,
  toScreen,
  vertices,
  withVertex,
  within,
  type Size,
  type View,
} from './tools'

const props = defineProps<{
  drawing: Drawing
  view: View
  size: Size
  /** Zooms by `by` about the box's point `x`, `y`. */
  zoomAt: (by: number, x: number, y: number) => void
}>()

/** CSS pixels: how near a press is to a point to be on it; how far a drag goes before it is one. */
const NEAR = 8
const DRAG = 4
/** How much nearer a turn of the wheel brings the picture, as the picture's own does. */
const WHEEL = 1.2
/** Frame pixels an arrow nudges by, and with Shift. */
const NUDGE = 1
const SHIFTED = 10
/** How long the keys rest before nudges end, ms. */
const REST = 500
const ARROWS: Record<string, Point> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
}

const svg = useTemplateRef('svg')
const drawing = computed(() => props.drawing.tool.value !== 'select')

/** `event`'s place in the box, CSS pixels. */
function boxPoint(event: MouseEvent): Point {
  const { left, top } = svg.value!.getBoundingClientRect()
  return [event.clientX - left, event.clientY - top]
}
const inFrame = (point: Point) => within(toFrame(props.view, point), props.size)
/** The crosshair's place in the frame: the box's middle. */
function middle(): Point {
  const { width, height } = svg.value!.getBoundingClientRect()
  return inFrame([width / 2, height / 2])
}
/** Whether the cursor is the crosshair, as the keys were used last, rather than the pointer. */
const aiming = ref(false)
watch(
  () => props.view,
  () => {
    if (aiming.value && drawing.value) props.drawing.aim(middle())
  },
)

/** A press while drawing, where it was. */
let pressed: Point | undefined
/** A shape, or its vertex, being dragged: from where, and where it was. */
let dragging: { k: number; vertex?: number; from: Point; was: Place } | undefined

function down(event: PointerEvent): void {
  if (event.button !== 0 || !drawing.value) return
  svg.value!.setPointerCapture?.(event.pointerId)
  aiming.value = false
  pressed = boxPoint(event)
  props.drawing.aim(inFrame(pressed))
  props.drawing.press(inFrame(pressed), NEAR / props.view.scale)
}
function grab(event: PointerEvent, k: number, vertex?: number): void {
  if (event.button !== 0 || drawing.value) return
  const shape = props.drawing.shapes.value[k]!
  ;(event.currentTarget as Element).setPointerCapture?.(event.pointerId)
  props.drawing.choose(k)
  dragging = { k, vertex, from: toFrame(props.view, boxPoint(event)), was: shape.at }
}
function move(event: PointerEvent): void {
  const at = boxPoint(event)
  if (dragging !== undefined) {
    const { k, vertex, from, was } = dragging
    const to = toFrame(props.view, at)
    props.drawing.put(
      k,
      vertex === undefined
        ? moved(was, [to[0] - from[0], to[1] - from[1]], props.size)
        : withVertex(was, vertex, within(to, props.size)),
    )
    return
  }
  aiming.value = false
  props.drawing.aim(inFrame(at))
}
function up(event: PointerEvent): void {
  if (dragging !== undefined) props.drawing.settle()
  dragging = undefined
  if (pressed === undefined) return
  pressed = undefined
  props.drawing.release(inFrame(boxPoint(event)), DRAG / props.view.scale)
}
function wheel(event: WheelEvent): void {
  if (!drawing.value) return
  event.preventDefault()
  const [x, y] = boxPoint(event)
  props.zoomAt(event.deltaY < 0 ? WHEEL : 1 / WHEEL, x, y)
}

/** Takes `event` if it is the layer's, before the picture acts on it. */
/** The nudges' end, once the keys rest. */
let resting: ReturnType<typeof setTimeout> | undefined
function rested(): void {
  clearTimeout(resting)
  resting = undefined
  props.drawing.settle()
}
onBeforeUnmount(() => resting !== undefined && rested())
function key(event: KeyboardEvent): void {
  const { tool, chosen, shapes } = props.drawing
  const take = (act: () => void) => {
    event.preventDefault()
    act()
  }
  const k = chosen.value
  if (k !== undefined && (event.key === 'Delete' || event.key === 'Backspace')) {
    return take(() => props.drawing.remove(k))
  }
  if (tool.value === 'select') {
    const way = ARROWS[event.key]
    const shape = k === undefined ? undefined : shapes.value[k]
    if (way !== undefined && shape !== undefined) {
      const by = event.shiftKey ? SHIFTED : NUDGE
      return take(() => {
        props.drawing.put(k!, moved(shape.at, [way[0] * by, way[1] * by], props.size))
        clearTimeout(resting)
        resting = setTimeout(rested, REST)
      })
    }
    if (event.key === 'Escape' && k !== undefined) take(() => props.drawing.choose(undefined))
    return
  }
  aiming.value = true
  props.drawing.aim(middle())
  if (event.key === ' ') take(() => props.drawing.press(middle(), 0))
  else if (event.key === 'Enter') take(() => props.drawing.close())
  else if (event.key === 'Escape' && props.drawing.draft.value.length > 0) {
    take(() => props.drawing.abandon())
  }
}
defineExpose({ key })

const onScreen = (points: readonly Point[]) => points.map((p) => toScreen(props.view, p))
const joined = (points: readonly Point[]) => points.map(([x, y]) => `${x},${y}`).join(' ')

/** Each shape as it is drawn: its kind, its outline on the page, and where its label goes. */
const drawn = computed(() =>
  props.drawing.shapes.value.map(({ at, label }, k) => {
    const { points, closed } = outline(at)
    const page = onScreen(points)
    const [x, y] = page.reduce(([lx, ly], [px, py]) => (py < ly ? [px, py] : [lx, ly]), page[0]!)
    return { k, kind: at.shape, page, points: joined(page), closed, label, labelAt: [x, y - NEAR] }
  }),
)
/** The chosen shape's handles, on the page, while choosing. */
const handles = computed(() => {
  const k = props.drawing.chosen.value
  const shape = k === undefined ? undefined : props.drawing.shapes.value[k]
  if (drawing.value || shape === undefined) return []
  return onScreen(vertices(shape.at))
})
/** The shape being drawn: its points so far and to the cursor, on the page; and its first. */
const draft = computed(() => {
  const { draft: points, cursor, tool } = props.drawing
  if (points.value.length === 0) return undefined
  const to = cursor.value === undefined ? [] : [cursor.value]
  if (tool.value === 'box' && cursor.value !== undefined) {
    const [[ax, ay], [bx, by]] = [points.value[0]!, cursor.value]
    const corners: Point[] = [
      [ax, ay],
      [bx, ay],
      [bx, by],
      [ax, by],
    ]
    return { points: joined(onScreen(corners)), first: undefined, closed: true }
  }
  const page = onScreen([...points.value, ...to])
  const first = tool.value === 'polygon' ? page[0] : undefined
  return { points: joined(page), first, closed: false }
})
</script>

<template>
  <svg
    ref="svg"
    class="shapes"
    :class="{ drawing }"
    aria-hidden="true"
    :data-tool="props.drawing.tool.value"
    @pointerdown="down"
    @pointermove="move"
    @pointerup="up"
    @pointercancel="up"
    @dblclick="props.drawing.close()"
    @wheel="wheel"
  >
    <g
      v-for="one in drawn"
      :key="one.k"
      class="shape"
      :class="{ chosen: one.k === props.drawing.chosen.value }"
      :data-shape="one.k"
      :data-kind="one.kind"
      @pointerdown="grab($event, one.k)"
    >
      <template v-if="one.kind === 'point'">
        <circle class="halo" :cx="one.page[0]![0]" :cy="one.page[0]![1]" r="5" />
        <circle class="line" :cx="one.page[0]![0]" :cy="one.page[0]![1]" r="5" />
      </template>
      <template v-else-if="one.closed">
        <polygon class="halo" :points="one.points" />
        <polygon class="line" :points="one.points" />
      </template>
      <template v-else>
        <polyline class="hit" :points="one.points" />
        <polyline class="halo" :points="one.points" />
        <polyline class="line" :points="one.points" />
      </template>
      <text class="label" :x="one.labelAt[0]" :y="one.labelAt[1]">{{ one.label }}</text>
    </g>
    <rect
      v-for="([x, y], vertex) in handles"
      :key="vertex"
      class="handle"
      :data-vertex="vertex"
      :x="x - 5"
      :y="y - 5"
      width="10"
      height="10"
      @pointerdown="grab($event, props.drawing.chosen.value!, vertex)"
    />
    <g v-if="draft" class="draft">
      <polygon v-if="draft.closed" class="halo" :points="draft.points" />
      <polygon v-if="draft.closed" class="line" :points="draft.points" />
      <polyline v-if="!draft.closed" class="halo" :points="draft.points" />
      <polyline v-if="!draft.closed" class="line" :points="draft.points" />
      <circle v-if="draft.first" class="first" :cx="draft.first[0]" :cy="draft.first[1]" r="5" />
    </g>
    <svg v-if="drawing" class="cross" x="50%" y="50%" overflow="visible">
      <path class="halo" d="M -9 0 H 9 M 0 -9 V 9" />
      <path class="line" d="M -9 0 H 9 M 0 -9 V 9" />
    </svg>
  </svg>
</template>

<style scoped>
.shapes {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
  overflow: visible;
  pointer-events: none;
  touch-action: none;
  user-select: none;
}

/* Drawing, the layer takes the pointer from the picture. */
.shapes.drawing {
  cursor: crosshair;
  pointer-events: all;
}

/* Choosing, a shape and a handle take it. */
.shapes:not(.drawing) .shape,
.handle {
  cursor: move;
  pointer-events: all;
}

.halo,
.line {
  fill: none;
  stroke-linejoin: round;
}

.halo {
  stroke: var(--overlay-halo);
  stroke-width: 4;
}

.line {
  stroke: var(--overlay-line);
  stroke-width: 1.5;
}

/* A line is hard to press: it is wider to the pointer than to the eye. */
.hit {
  fill: none;
  stroke: var(--line-clear);
  stroke-width: 16;
}

.shape polyline {
  pointer-events: stroke;
}

.chosen .line {
  stroke-width: 3;
}

.chosen .halo {
  stroke-width: 6;
}

.draft .line {
  stroke-dasharray: 6 4;
}

.handle,
.first {
  fill: var(--overlay-line);
  stroke: var(--overlay-halo);
  stroke-width: 2;
}

.label {
  fill: var(--overlay-line);
  stroke: var(--overlay-halo);
  stroke-width: 3;
  paint-order: stroke;
  font-size: var(--font-size-small);
}

/* The crosshair shows where Space adds a point: to one moving the picture by its keys. */
.cross {
  visibility: hidden;
}

:focus-visible > .shapes .cross {
  visibility: visible;
}
</style>
