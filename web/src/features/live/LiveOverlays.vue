<script setup lang="ts">
// The overlays' layer (P4.05b′, ADR-0040): elements over the live view's canvas, placed in the
// frame's pixels through the view's one transform, so each follows the frame as it is zoomed and
// panned. As OScope's ADR-0049 has it, geometry is drawn as elements, and its handles are reached
// by the keyboard: the lines in an SVG in the canvas's device pixels, and the ROI and its four
// corners as buttons placed in hundredths of the canvas. The ROI moves by a drag on it, or by the
// arrows when it has the focus; a corner stretches it the same two ways. The layer clips, rather
// than scrolls, what is outside it, so a handle focused off the canvas moves nothing; the wheel
// over the layer reaches the view, and zooms.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { CORNERS, moved, stepOf, stretched, type Corner } from './roi'
import { toDevice, toFrame, type Box, type Point, type View } from './view'

const props = defineProps<{
  /** How the frame is shown on the canvas. */
  view: View
  /** Whether the crosshair is shown. */
  crosshair: boolean
  /** The ROI, in the frame's pixels; none shown when `undefined`. */
  roi: Box | undefined
}>()
const emit = defineEmits<{ roi: [roi: Box] }>()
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
</script>

<template>
  <div ref="layer" class="layer">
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
.lines line {
  vector-effect: non-scaling-stroke;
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
.corner {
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
.roi:focus-visible,
.corner:focus-visible {
  outline: var(--focus-width) solid var(--focus-colour);
  outline-offset: var(--focus-width);
}
</style>
