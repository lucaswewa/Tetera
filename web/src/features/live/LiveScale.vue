<script setup lang="ts">
// The live view's scale bar (P4.06c′, ADR-0041): 1, 2 or 5 × 10ⁿ µm, the shortest at least 60
// CSS pixels long, over the frame's bottom-left corner. It follows the zoom, and the frame
// pixel's size, which a change of objective, mode or binning changes; *nominal* when no
// calibration measured it.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { barLength, type FramePixel } from './scale'
import type { View } from './view'

const props = defineProps<{
  /** How the frame is shown on the canvas. */
  view: View
  /** A frame pixel's size at the sample. */
  pixel: FramePixel
  /** CSS pixels a device pixel of the canvas. */
  perDevice: number
}>()
const { t } = useI18n()

const bar = computed(() => {
  const { view, pixel, perDevice } = props
  const length = barLength(pixel.x / (view.scale * perDevice))
  if (length === undefined) return undefined
  const device = (length / pixel.x) * view.scale
  const text =
    length >= 1_000
      ? t('live.mm', { length: (length / 1_000).toLocaleString() })
      : t('live.um', { length: length.toLocaleString() })
  return {
    length,
    width: `${device * perDevice}px`,
    text: pixel.nominal ? t('live.nominal', { length: text }) : text,
  }
})
</script>

<template>
  <div
    v-if="bar !== undefined"
    class="scale"
    role="img"
    :aria-label="t('live.scale', { length: bar.text })"
    :data-length="bar.length"
    :data-nominal="pixel.nominal"
  >
    <span class="text" aria-hidden="true">{{ bar.text }}</span>
    <span class="bar" :style="{ inlineSize: bar.width }" />
  </div>
</template>

<style scoped>
.scale {
  position: absolute;
  inset-block-end: var(--space-3);
  inset-inline-start: var(--space-3);
  display: grid;
  justify-items: start;
  gap: var(--space-1);
  pointer-events: none;
}
.text {
  padding: 0 var(--space-1);
  border-radius: var(--radius-raised);
  background: var(--surface-raised);
  color: var(--text);
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
}
/* The overlays' line and halo, as the crosshair's, whatever the theme: seen on a bright field
 * and a dark one. */
.bar {
  block-size: 4px;
  min-inline-size: 1px;
  background: var(--overlay-line);
  box-shadow: 0 0 0 1.5px var(--overlay-halo);
}
</style>
