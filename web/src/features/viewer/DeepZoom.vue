<script setup lang="ts">
// A picture in deep zoom, with what lies over it (P4.08b′, ADR-0042). The wheel and the drag are
// OpenSeadragon's; the keys are the app's: plus and minus zoom, the arrows move, 0 shows the whole.
// What its place is on the page goes to the slot, for what is drawn over it, with a way to zoom
// about a point; and each key goes to `key` first, which takes it by preventing its default
// (P4.10a′).
import { onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { useApi } from '../../api/client'
import type { Picture } from '../../api/media'
import { openDeepZoom, type Box, type Layer, type Size, type View } from './deepZoom'

const props = defineProps<{
  label: string
  base: Layer
  layers: readonly Layer[]
  /** The pictures likely to be asked for next. */
  next: readonly Picture[]
}>()
const emit = defineEmits<{
  /** The picture's pixel under the pointer, or none. */
  cursor: [at: { x: number; y: number } | undefined]
  failed: [why: string | undefined]
  /** A key, before the picture acts on it. */
  key: [event: KeyboardEvent]
  /** The picture was clicked, not dragged, at this pixel of it, drawn `scale` CSS pixels to one. */
  picked: [at: { x: number; y: number }, scale: number]
}>()

const api = useApi()
const element = useTemplateRef('element')
const view = shallowRef<View>()
const size = shallowRef<Size>()
const busy = ref(true)
const sharp = ref(false)
let zoom: ReturnType<typeof openDeepZoom> | undefined

function show() {
  zoom?.show(props.base, props.layers, props.next)
}
onMounted(() => {
  const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  const told = {
    view: (now: View) => (view.value = now),
    shown: (now: Size | undefined) => {
      size.value = now
      busy.value = false
    },
    failed: (why: string) => emit('failed', why),
    picked: (at: { x: number; y: number }, scale: number) => emit('picked', at, scale),
    sharp: (now: boolean) => (sharp.value = now),
  }
  zoom = openDeepZoom(element.value!, api, told, still)
  show()
})
onBeforeUnmount(() => zoom?.close())
watch(
  () => props.base.key,
  () => {
    busy.value = true
    emit('failed', undefined)
  },
)
watch(() => [props.base.key, props.layers], show)

/** How far a key goes: CSS pixels, and times nearer. */
const STEP = 80
const NEARER = 1.5
const KEYS: Record<string, () => void> = {
  '+': () => zoom?.zoomBy(NEARER),
  '=': () => zoom?.zoomBy(NEARER),
  '-': () => zoom?.zoomBy(1 / NEARER),
  '0': () => zoom?.home(),
  ArrowLeft: () => zoom?.panBy(-STEP, 0),
  ArrowRight: () => zoom?.panBy(STEP, 0),
  ArrowUp: () => zoom?.panBy(0, -STEP),
  ArrowDown: () => zoom?.panBy(0, STEP),
}
function key(event: KeyboardEvent) {
  if (event.ctrlKey || event.altKey || event.metaKey) return
  emit('key', event)
  if (event.defaultPrevented) return
  const act = KEYS[event.key]
  if (act === undefined) return
  event.preventDefault()
  act()
}

function point(event: PointerEvent) {
  if (view.value === undefined || size.value === undefined) return
  const { left, top } = element.value!.getBoundingClientRect()
  const x = (event.clientX - left - view.value.x) / view.value.scale
  const y = (event.clientY - top - view.value.y) / view.value.scale
  const on = x >= 0 && y >= 0 && x < size.value.width && y < size.value.height
  emit('cursor', on ? { x, y } : undefined)
}

const zoomAt = (by: number, x: number, y: number) => zoom?.zoomAt(by, x, y)

defineExpose({
  nearer: () => zoom?.zoomBy(NEARER),
  farther: () => zoom?.zoomBy(1 / NEARER),
  whole: () => zoom?.home(),
  /** `box`, of the picture's pixels, in the middle of the view, near enough to see (P4.10b′). */
  look: (box: Box) => zoom?.look(box),
})
</script>

<template>
  <div
    class="deep"
    tabindex="0"
    role="group"
    :aria-label="label"
    :aria-busy="busy"
    :data-sharp="sharp"
    :data-scale="view?.scale"
    @keydown="key"
    @pointermove="point"
    @pointerleave="emit('cursor', undefined)"
  >
    <div ref="element" class="pictures" />
    <slot v-if="view && size" :view="view" :size="size" :zoom-at="zoomAt" />
  </div>
</template>

<style scoped>
.deep {
  position: relative;
  min-block-size: 240px;
  overflow: clip;
  border-radius: var(--radius-raised);
  background: var(--surface-rail);
}

/* Inside the picture: its box clips what is outside it. */
.deep:focus-visible {
  outline-offset: calc(-2 * var(--focus-width));
}

.pictures {
  position: absolute;
  inset: 0;
}

/* The navigator over what lies over the picture: outlines and shapes are drawn under it. */
.pictures :deep(.navigator) {
  z-index: 1;
}
</style>
