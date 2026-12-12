<script setup lang="ts">
// The overlays' layer (P4.05b′, ADR-0040): elements over the live view's canvas, placed in the
// frame's pixels through the view's one transform, so each follows the frame as it is zoomed and
// panned. As OScope's ADR-0049 has it, geometry is drawn as elements, and its handles are reached
// by the keyboard: the lines in an SVG in the canvas's device pixels, and the ROI and its four
// corners as buttons placed in hundredths of the canvas. The ROI moves by a drag on it, or by the
// arrows when it has the focus; a corner stretches it the same two ways. The layer clips, rather
// than scrolls, what is outside it, so a handle focused off the canvas moves nothing; the wheel
// over the layer reaches the view, and zooms. Under them, those that read the server's statistics
// (P4.05b″): the saturated cells, and the profiles through a point, their lines over the frame and
// their values along the canvas's bottom and right edges; the point is a handle the arrows move.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { along, pixelAt, through, type LiveStatistics } from './readings'
import { CORNERS, moved, stepOf, stretched, type Corner } from './roi'
import { toDevice, toFrame, type Box, type Point, type View } from './view'

/** The profiles: the point they run through, and the statistics, which show them once they are
 * through it. */
export interface Profiles {
  point: Point
  statistics: LiveStatistics | undefined
}

const props = defineProps<{
  /** How the frame is shown on the canvas. */
  view: View
  /** Whether the crosshair is shown. */
  crosshair: boolean
  /** The ROI, in the frame's pixels; none shown when `undefined`. */
  roi: Box | undefined
  /** The saturated cells, in the frame's pixels; none shown when `undefined`. */
  saturated?: readonly Box[] | undefined
  /** The profiles; none shown when `undefined`. */
  profiles?: Profiles | undefined
}>()
const emit = defineEmits<{ roi: [roi: Box]; point: [point: Point] }>()
const { t } = useI18n()
const layer = ref<HTMLDivElement>()

/** A device pixel's place on the canvas, across or down, in CSS. */
const across = (x: number) => `${(x / props.view.canvas.width) * 100}%`
const down = (y: number) => `${(y / props.view.canvas.height) * 100}%`

/** The crosshair: a line across the frame and one down it, through its centre, device pixels. */
const cross = computed(() => {
  const { frame } = props.view
  const from = toDevice(props.view, { x: 0, y: 0 })
  const to = toDevice(props.view, { x: frame.width, y: frame.height })
  const centre = toDevice(props.view, { x: frame.width / 2, y: frame.height / 2 })
  return [
    { x1: from.x, y1: centre.y, x2: to.x, y2: centre.y },
    { x1: centre.x, y1: from.y, x2: centre.x, y2: to.y },
  ]
})

/** The ROI on the canvas: its box, and each corner, in CSS. */
const shown = computed(() => {
  const roi = props.roi
  if (roi === undefined) return undefined
  const from = toDevice(props.view, roi)
  const to = toDevice(props.view, { x: roi.x + roi.width, y: roi.y + roi.height })
  const at = (x: number, y: number) => ({ left: across(x), top: down(y) })
  return {
    box: { ...at(from.x, from.y), width: across(to.x - from.x), height: down(to.y - from.y) },
    corners: {
      'top-left': at(from.x, from.y),
      'top-right': at(to.x, from.y),
      'bottom-left': at(from.x, to.y),
      'bottom-right': at(to.x, to.y),
    } satisfies Record<Corner, unknown>,
  }
})

/** The frame's point under the pointer. */
function under(event: PointerEvent): Point {
  const box = layer.value!.getBoundingClientRect()
  const { width, height } = props.view.canvas
  return toFrame(props.view, {
    x: ((event.clientX - box.left) * width) / box.width,
    y: ((event.clientY - box.top) * height) / box.height,
  })
}

/** What a handle moves: the ROI, or one of its corners. */
type Handle = Corner | 'roi'

/** A drag under way: its handle, and the ROI and the frame's point it started from. */
let dragging: { handle: Handle; roi: Box; from: Point } | undefined

/** `roi` with `handle` moved `dx`, `dy` frame pixels. */
function change(handle: Handle, roi: Box, dx: number, dy: number) {
  const { frame } = props.view
  emit('roi', handle === 'roi' ? moved(roi, dx, dy, frame) : stretched(roi, handle, dx, dy, frame))
}

function press(handle: Handle, event: PointerEvent) {
  // With Shift, the view's: a drag draws another ROI, wherever it begins.
  if (props.roi === undefined || event.button !== 0 || !event.isPrimary || event.shiftKey) return
  // The ROI's, not the view's: it doesn't pan.
  event.stopPropagation()
  ;(event.currentTarget as Element).setPointerCapture?.(event.pointerId)
  dragging = { handle, roi: props.roi, from: under(event) }
}

function drag(event: PointerEvent) {
  if (dragging === undefined) return
  event.stopPropagation()
  const to = under(event)
  change(dragging.handle, dragging.roi, to.x - dragging.from.x, to.y - dragging.from.y)
}

function release() {
  dragging = undefined
}

/** The arrows move the focused handle a frame pixel, ten with Shift. */
function key(handle: Handle, event: KeyboardEvent) {
  const step = stepOf(event)
  if (step === undefined || props.roi === undefined) return
  event.preventDefault()
  event.stopPropagation()
  change(handle, props.roi, step.x, step.y)
}

const COLOURS = ['red', 'green', 'blue'] as const
/** A device pixel's place, to a hundredth, for an SVG's points. */
const hundredths = (value: number) => Math.round(value * 100) / 100

/** The saturated cells, as one path in device pixels. */
const saturation = computed(() =>
  (props.saturated ?? [])
    .map((cell) => {
      const from = toDevice(props.view, cell)
      const to = toDevice(props.view, { x: cell.x + cell.width, y: cell.y + cell.height })
      const [x0, y0, x1, y1] = [from.x, from.y, to.x, to.y].map(hundredths)
      return `M${x0} ${y0}H${x1}V${y1}H${x0}Z`
    })
    .join(''),
)

/** The profiles' lines: across and down the frame, through the middle of the point's pixel. */
const pointLines = computed(() => {
  const point = props.profiles?.point
  if (point === undefined) return []
  const { frame } = props.view
  const from = toDevice(props.view, { x: 0, y: 0 })
  const to = toDevice(props.view, { x: frame.width, y: frame.height })
  const at = toDevice(props.view, { x: point.x + 0.5, y: point.y + 0.5 })
  return [
    { x1: from.x, y1: at.y, x2: to.x, y2: at.y },
    { x1: at.x, y1: from.y, x2: at.x, y2: to.y },
  ]
})

/** How far a profile reaches into the canvas from its edge at the full scale, device pixels. */
const REACH = 0.2

/** Each colour's profiles, once the statistics are through the point: the row's along the
 * canvas's bottom edge, under the frame's columns, and the column's along its right edge, beside
 * the frame's rows. */
const graphs = computed(() => {
  const profiles = props.profiles
  const statistics = profiles?.statistics
  const { view } = props
  if (statistics === undefined || !through(statistics, profiles!.point, view.frame))
    return undefined
  const { width, height } = view.canvas
  const band = Math.min(width, height) * REACH
  const full = statistics.full_scale
  return COLOURS.flatMap((colour, i) => [
    {
      which: 'row',
      colour,
      points: along(statistics.row_profile[i] ?? [], full)
        .map(({ at, share }) => {
          const x = toDevice(view, { x: at, y: 0 }).x
          return `${hundredths(x)},${hundredths(height - share * band)}`
        })
        .join(' '),
    },
    {
      which: 'column',
      colour,
      points: along(statistics.column_profile[i] ?? [], full)
        .map(({ at, share }) => {
          const y = toDevice(view, { x: 0, y: at }).y
          return `${hundredths(width - share * band)},${hundredths(y)}`
        })
        .join(' '),
    },
  ])
})

/** The point's handle, in CSS: at the middle of its pixel. */
const pointAt = computed(() => {
  const point = props.profiles?.point
  if (point === undefined) return undefined
  const at = toDevice(props.view, { x: point.x + 0.5, y: point.y + 0.5 })
  return { left: across(at.x), top: down(at.y) }
})

/** The arrows move the point a frame pixel, ten with Shift, within the frame. */
function movePoint(event: KeyboardEvent) {
  const step = stepOf(event)
  const point = props.profiles?.point
  if (step === undefined || point === undefined) return
  event.preventDefault()
  event.stopPropagation()
  emit('point', pixelAt({ x: point.x + step.x, y: point.y + step.y }, props.view.frame))
}
</script>

<template>
  <div ref="layer" class="layer">
    <svg
      v-if="saturated !== undefined"
      class="lines"
      data-overlay="saturation"
      :data-cells="saturated.length"
      :viewBox="`0 0 ${view.canvas.width} ${view.canvas.height}`"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <path class="saturated" :d="saturation" />
    </svg>
    <svg
      v-if="profiles !== undefined"
      class="lines"
      data-overlay="profiles"
      :data-row="profiles.point.y"
      :data-column="profiles.point.x"
      :data-profiles="graphs === undefined ? 'working' : 'shown'"
      :data-seq="graphs === undefined ? undefined : profiles.statistics?.seq"
      :viewBox="`0 0 ${view.canvas.width} ${view.canvas.height}`"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <g v-for="(line, i) in pointLines" :key="i">
        <line class="halo" v-bind="line" />
        <line class="line dashed" v-bind="line" />
      </g>
      <template v-for="graph in graphs ?? []" :key="`${graph.which} ${graph.colour}`">
        <polyline class="halo" :points="graph.points" />
        <polyline
          :class="graph.colour"
          :data-profile="graph.which"
          :data-colour="graph.colour"
          :points="graph.points"
        />
      </template>
    </svg>
    <svg
      v-if="crosshair"
      class="lines"
      data-overlay="crosshair"
      :viewBox="`0 0 ${view.canvas.width} ${view.canvas.height}`"
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      <g v-for="(line, i) in cross" :key="i">
        <line class="halo" v-bind="line" />
        <line class="line" v-bind="line" />
      </g>
    </svg>
    <template v-if="roi !== undefined && shown !== undefined">
      <button
        type="button"
        class="roi"
        data-overlay="roi"
        :style="shown.box"
        :aria-label="t('live.roiMove', { ...roi })"
        aria-describedby="live-roi-keys"
        @pointerdown="press('roi', $event)"
        @pointermove="drag"
        @pointerup="release"
        @pointercancel="release"
        @keydown="key('roi', $event)"
      />
      <button
        v-for="corner in CORNERS"
        :key="corner"
        type="button"
        class="corner"
        :data-corner="corner"
        :style="shown.corners[corner]"
        :aria-label="t(`live.corner.${corner}`)"
        aria-describedby="live-roi-keys"
        @pointerdown="press(corner, $event)"
        @pointermove="drag"
        @pointerup="release"
        @pointercancel="release"
        @keydown="key(corner, $event)"
      />
      <span id="live-roi-keys" class="visually-hidden">{{ t('live.roiKeys') }}</span>
    </template>
    <template v-if="profiles !== undefined && pointAt !== undefined">
      <button
        type="button"
        class="point"
        data-overlay="point"
        :style="pointAt"
        :aria-label="t('live.point', { ...profiles.point })"
        aria-describedby="live-point-keys"
        @keydown="movePoint"
      />
      <span id="live-point-keys" class="visually-hidden">{{ t('live.pointKeys') }}</span>
    </template>
  </div>
</template>

<style scoped>
.layer {
  position: absolute;
  inset: 0;
  /* Clipped, not a scroller: focus on a handle off the canvas scrolls nothing. */
  overflow: clip;
  pointer-events: none;
}
.lines {
  position: absolute;
  inset: 0;
  inline-size: 100%;
  block-size: 100%;
}
.lines line,
.lines polyline {
  fill: none;
  vector-effect: non-scaling-stroke;
}
.saturated {
  fill: var(--overlay-saturated);
}
.dashed {
  stroke-dasharray: 6 4;
}
polyline.halo {
  stroke-width: 3.5px;
}
.red {
  stroke: var(--channel-red);
  stroke-width: 1.5px;
}
.green {
  stroke: var(--channel-green);
  stroke-width: 1.5px;
}
.blue {
  stroke: var(--channel-blue);
  stroke-width: 1.5px;
}
.halo {
  stroke: var(--overlay-halo);
  stroke-width: 3px;
}
.line {
  stroke: var(--overlay-line);
  stroke-width: 1px;
}
.roi,
.corner,
.point {
  position: absolute;
  margin: 0;
  padding: 0;
  pointer-events: auto;
  touch-action: none;
}
.roi {
  box-sizing: border-box;
  border: var(--hairline) solid var(--overlay-line);
  background: none;
  box-shadow:
    0 0 0 var(--hairline) var(--overlay-halo),
    inset 0 0 0 var(--hairline) var(--overlay-halo);
  cursor: move;
}
/* A target of 24 px, its square 8 px, at the corner's point. */
.corner {
  inline-size: 24px;
  block-size: 24px;
  translate: -50% -50%;
  border: none;
  background: none;
  cursor: nwse-resize;
}
.corner[data-corner='top-right'],
.corner[data-corner='bottom-left'] {
  cursor: nesw-resize;
}
.corner::before {
  content: '';
  position: absolute;
  inset: 8px;
  background: var(--overlay-line);
  box-shadow: 0 0 0 var(--hairline) var(--overlay-halo);
}
/* The profiles' point: a target of 24 px, a ring of 12 px at its pixel's middle. The view's,
   under the pointer: a click picks the point, a drag pans. */
.point {
  inline-size: 24px;
  block-size: 24px;
  translate: -50% -50%;
  border: none;
  background: none;
  pointer-events: none;
}
.point::before {
  content: '';
  position: absolute;
  inset: 6px;
  border: 2px solid var(--overlay-line);
  border-radius: 50%;
  box-shadow:
    0 0 0 var(--hairline) var(--overlay-halo),
    inset 0 0 0 var(--hairline) var(--overlay-halo);
}
.roi:focus-visible,
.corner:focus-visible,
.point:focus-visible {
  outline: var(--focus-width) solid var(--focus-colour);
  outline-offset: var(--focus-width);
}
</style>
