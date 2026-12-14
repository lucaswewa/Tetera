<script setup lang="ts">
// A volume's three slices (P4.10c′, ADR-0042): each read through the slice route at the slices'
// level, drawn on a canvas at its own voxels, a pixel a voxel, through the preset's colours; a
// crosshair on each at the point the three share; a click on one moving the point along the two
// axes it shows, so that the other two slices move. A read is given up when another of the same
// slice is asked for, or the view is left.
import { computed, onBeforeUnmount, reactive, ref, shallowReactive, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import { slice, type Triple, type VolumeMeta, type Voxels } from '../../api/media'
import type { Preset } from './presets'
import {
  AXES,
  indexOf,
  lookupOf,
  moved,
  pixelsOf,
  planeOf,
  VIEWS,
  type Axis,
  type Layout,
} from './slices'

const props = defineProps<{
  meta: VolumeMeta
  level: number
  preset: Preset
  layout: Layout
  /** The gap between the slices, CSS pixels, as the layout was made with. */
  gap: number
}>()
const point = defineModel<Triple>('point', { required: true })
const { t } = useI18n()
const api = useApi()

/** The slices, as they are laid out: from above, then along x to its right, then along y. */
const SHOWN = ['z', 'x', 'y'] as const

const at = computed(() => props.meta.levels[props.level]!)
const planes = computed(
  () =>
    Object.fromEntries(AXES.map((axis) => [axis, planeOf(point.value, at.value, axis)])) as Record<
      Axis,
      number
    >,
)
const sizeOf = (axis: Axis) => at.value.size[indexOf(axis)]
/** Where the point lies along `axis`, as a share of the slice's side. */
const share = (axis: Axis) => ((planes.value[axis] + 0.5) / sizeOf(axis)) * 100

const canvases: Partial<Record<Axis, HTMLCanvasElement | null>> = {}
/** Each slice as read: its voxels, and the plane they are of. */
const got = shallowReactive<Partial<Record<Axis, { plane: number; voxels: Voxels }>>>({})
const failed = ref<string>()
const stops = reactive<Partial<Record<Axis, AbortController>>>({})

/** Reads the slice across `axis` at the point, unless it is the one shown. */
async function read(axis: Axis) {
  const [plane, level, id] = [planes.value[axis], props.level, props.meta.id]
  stops[axis]?.abort()
  const mine = new AbortController()
  stops[axis] = mine
  try {
    const voxels = await slice(api, id, { axis, at: plane, level }, { signal: mine.signal })
    if (mine.signal.aborted) return
    got[axis] = { plane, voxels }
    failed.value = undefined
  } catch (e) {
    if (mine.signal.aborted) return
    failed.value = e instanceof Error ? e.message : String(e)
  }
}

for (const axis of AXES) {
  watch(
    () => `${props.meta.id} ${props.level} ${planes.value[axis]}`,
    () => void read(axis),
    { immediate: true },
  )
}

/** Draws the slice across `axis` as read, a pixel a voxel. */
function paint(axis: Axis) {
  const [canvas, read] = [canvases[axis] ?? undefined, got[axis]]
  const pen = canvas?.getContext('2d') ?? undefined
  if (canvas === undefined || pen === undefined || read === undefined) return
  const { width, height, pixels } = pixelsOf(read.voxels, axis, lookup.value)
  ;[canvas.width, canvas.height] = [width, height]
  const image = pen.createImageData(width, height)
  image.data.set(pixels)
  pen.putImageData(image, 0, 0)
}
const lookup = computed(() => lookupOf(props.preset))
watch(
  () => [lookup.value, got.x, got.y, got.z],
  () => AXES.forEach(paint),
  { flush: 'post' },
)

/** The point moved to where the slice across `axis` was clicked. */
function clicked(axis: Axis, event: MouseEvent) {
  const box = (event.currentTarget as HTMLElement).getBoundingClientRect()
  if (box.width === 0 || box.height === 0) return
  const { across, down } = VIEWS[axis]
  point.value = moved(point.value, at.value, {
    [across]: Math.floor(((event.clientX - box.left) / box.width) * sizeOf(across)),
    [down]: Math.floor(((event.clientY - box.top) / box.height) * sizeOf(down)),
  })
}

onBeforeUnmount(() => AXES.forEach((axis) => stops[axis]?.abort()))

const grid = computed(() => {
  const { z, x, y } = props.layout.views
  return {
    gridTemplateColumns: `${z.width}px ${x.width}px`,
    gridTemplateRows: `${z.height}px ${y.height}px`,
    gap: `${props.gap}px`,
  }
})
</script>

<template>
  <div class="slices" :style="grid">
    <figure
      v-for="axis in SHOWN"
      :key="axis"
      :class="['slice', `along-${axis}`]"
      :data-axis="axis"
      :data-plane="got[axis]?.plane"
    >
      <canvas
        :ref="(element) => (canvases[axis] = element as HTMLCanvasElement | null)"
        role="img"
        :aria-label="t(`volume.slice.${axis}`, { n: planes[axis] + 1, of: sizeOf(axis) })"
        @click="clicked(axis, $event)"
      />
      <span class="line down" :style="{ left: `${share(VIEWS[axis].across)}%` }" />
      <span class="line across" :style="{ top: `${share(VIEWS[axis].down)}%` }" />
      <figcaption>
        {{ t('volume.slice.at', { axis, n: planes[axis] + 1, of: sizeOf(axis) }) }}
      </figcaption>
    </figure>
    <p v-if="failed" class="failed" role="alert">{{ t('volume.slice.failed', { why: failed }) }}</p>
  </div>
</template>

<style scoped>
.slices {
  display: grid;
  grid-template-areas:
    'z x'
    'y failed';
  place-content: center;
  block-size: 100%;
}

.slice {
  position: relative;
  margin: 0;
  overflow: hidden;
}

.along-z {
  grid-area: z;
}

.along-x {
  grid-area: x;
}

.along-y {
  grid-area: y;
}

canvas {
  display: block;
  inline-size: 100%;
  block-size: 100%;
  cursor: crosshair;
  image-rendering: pixelated;
}

.line {
  position: absolute;
  background: var(--overlay-line);
  box-shadow: 0 0 0 var(--hairline) var(--overlay-halo);
  pointer-events: none;
}

.line.down {
  inset-block: 0;
  inline-size: 1px;
}

.line.across {
  inset-inline: 0;
  block-size: 1px;
}

figcaption {
  position: absolute;
  inset-block-start: var(--space-1);
  inset-inline-start: var(--space-1);
  padding: 0 var(--space-1);
  background: var(--overlay-halo);
  color: var(--overlay-line);
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
  pointer-events: none;
}

.failed {
  grid-area: failed;
  margin: var(--space-2);
  color: var(--danger);
}
</style>
