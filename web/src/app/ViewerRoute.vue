<script setup lang="ts">
// The viewer's page with its drawing tools (P4.10a′): a frame in deep zoom, the shapes drawn on it
// over it, and their panel in the pane, the picture's keys going to the shapes first; the shapes
// kept by the server, and measured in a table under the picture (P4.10a″); and the outlines found in
// it, chosen over it in the viewer's pane, drawn under them, one chosen by a click (P4.10b). Made
// here, in `app/`, as the page joins features.
import { ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../api/client'
import { useDrawing } from '../features/annotations/drawing'
import { useKept } from '../features/annotations/kept'
import MeasureTable from '../features/annotations/MeasureTable.vue'
import ShapesLayer from '../features/annotations/ShapesLayer.vue'
import ShapesPanel from '../features/annotations/ShapesPanel.vue'
import OutlinesLayer from '../features/results/OutlinesLayer.vue'
import { useLook } from '../features/theme/look'
import { useOutlines } from '../features/results/useOutlines'
import type { Outlined } from '../features/viewer/layers'
import ViewerPage from '../features/viewer/ViewerPage.vue'

const props = defineProps<{ dataset: string; what: string }>()
const { t } = useI18n()
const drawing = useDrawing({
  of: () =>
    /^[1-9]\d*$/.test(props.what)
      ? { dataset: props.dataset, frame: Number(props.what) - 1 }
      : undefined,
  name: (kind, n) => t('annotations.named', { kind: t(`annotations.kinds.${kind}`), n }),
})
const api = useApi()
const { standing, unread } = useKept(api, drawing, () => props.dataset)
const outlined = ref<Outlined[]>([])
const found = useOutlines(api, () => outlined.value)
const look = useLook()
const layer = useTemplateRef('layer')
</script>

<template>
  <ViewerPage
    :dataset="dataset"
    :what="what"
    @key="layer?.key($event)"
    @outlines="outlined = $event"
    @picked="found.pick"
  >
    <template #tools="{ pixel }">
      <ShapesPanel :drawing="drawing" :pixel="pixel" :standing="standing" :unread="unread" />
    </template>
    <template #over="{ view, size, zoomAt, pixel }">
      <OutlinesLayer
        :shown="found.shown.value"
        :chosen="found.chosen.value"
        :view="view"
        :pixel="pixel"
        :unread="found.unread.value"
        :look="`${look.scheme} ${look.accent}`"
      />
      <ShapesLayer ref="layer" :drawing="drawing" :view="view" :size="size" :zoom-at="zoomAt" />
    </template>
    <template #below="{ pixel, tables }">
      <MeasureTable :drawing="drawing" :pixel="pixel" :tables="tables" />
    </template>
  </ViewerPage>
</template>
