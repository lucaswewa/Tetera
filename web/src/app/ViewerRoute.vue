<script setup lang="ts">
// The viewer's page with its drawing tools (P4.10a′): a frame in deep zoom, the shapes drawn on it
// over it, and their panel in the pane, the picture's keys going to the shapes first. Made here, in
// `app/`, as the page joins features.
import { useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useDrawing } from '../features/annotations/drawing'
import ShapesLayer from '../features/annotations/ShapesLayer.vue'
import ShapesPanel from '../features/annotations/ShapesPanel.vue'
import ViewerPage from '../features/viewer/ViewerPage.vue'

const props = defineProps<{ dataset: string; what: string }>()
const { t } = useI18n()
const drawing = useDrawing({
  of: () => (/^[1-9]\d*$/.test(props.what) ? `${props.dataset}/${props.what}` : undefined),
  name: (kind, n) => t('annotations.named', { kind: t(`annotations.kinds.${kind}`), n }),
})
const layer = useTemplateRef('layer')
</script>

<template>
  <ViewerPage :dataset="dataset" :what="what" @key="layer?.key($event)">
    <template #tools="{ pixel }">
      <ShapesPanel :drawing="drawing" :pixel="pixel" />
    </template>
    <template #over="{ view, size, zoomAt }">
      <ShapesLayer ref="layer" :drawing="drawing" :view="view" :size="size" :zoom-at="zoomAt" />
    </template>
  </ViewerPage>
</template>
