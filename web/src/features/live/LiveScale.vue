<script setup lang="ts">
// The live view's scale bar (P4.06c′, ADR-0041): 1, 2 or 5 × 10ⁿ µm, the shortest at least 60
// CSS pixels long, over the frame's bottom-left corner. It follows the zoom, and the frame
// pixel's size, which a change of objective, mode or binning changes; *nominal* when no
// calibration measured it.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { barLength } from '../../ui/scale'
import ScaleBar from '../../ui/ScaleBar.vue'
import type { FramePixel } from './scale'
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
  const said = pixel.nominal ? t('live.nominal', { length: text }) : text
  return {
    length,
    width: device * perDevice,
    text: said,
    label: t('live.scale', { length: said }),
  }
})
</script>

<template>
  <ScaleBar v-if="bar !== undefined" v-bind="bar" :data-nominal="pixel.nominal" />
</template>
