<script setup lang="ts">
// The viewer's page with its drawing tools (P4.10a′): a frame in deep zoom, the shapes drawn on it
// over it, and their panel in the pane, the picture's keys going to the shapes first; the shapes
// kept by the server, and measured in a table under the picture (P4.10a″); and the outlines found in
// it, chosen over it in the viewer's pane, drawn under them, one chosen by a click (P4.10b). Under
// the picture, the measurements, or the table or the summary of a run that found outlines, one at
// a time; a row of the table centres the frame on its outline and chooses it, and an outline
// clicked shows its table and marks its row (P4.10b′). Made here, in `app/`, as the page joins
// features.
import { computed, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../api/client'
import { useDrawing } from '../features/annotations/drawing'
import { useKept } from '../features/annotations/kept'
import MeasureTable from '../features/annotations/MeasureTable.vue'
import ShapesLayer from '../features/annotations/ShapesLayer.vue'
import ShapesPanel from '../features/annotations/ShapesPanel.vue'
import FoundSummary from '../features/results/FoundSummary.vue'
import FoundTable from '../features/results/FoundTable.vue'
import OutlinesLayer from '../features/results/OutlinesLayer.vue'
import { useLook } from '../features/theme/look'
import { useOutlines } from '../features/results/useOutlines'
import type { Outlined } from '../features/viewer/layers'
import ViewerPage from '../features/viewer/ViewerPage.vue'
import ToggleGroup, { type Choice } from '../ui/ToggleGroup.vue'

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
const viewer = useTemplateRef('viewer')

const MEASUREMENTS = 'measurements'
/** What is asked for under the picture: the measurements, or a run's table or summary, by its
 * artifact's id. */
const below = ref(MEASUREMENTS)
const options = computed(() => {
  const all = new Map<string, Choice>([
    [MEASUREMENTS, { value: MEASUREMENTS, label: t('outlines.measurements') }],
  ])
  for (const { table, report } of outlined.value) {
    for (const made of [table, report]) {
      if (made) all.set(made.artifact, { value: made.artifact, label: made.name })
    }
  }
  return [...all.values()]
})
/** What is shown under it: what is asked for while it is offered. */
const shown = computed(() =>
  options.value.some(({ value }) => value === below.value) ? below.value : MEASUREMENTS,
)
const table = computed(() => {
  const set = outlined.value.find((one) => one.table?.artifact === shown.value)
  return set && { set: set.artifact, table: { ...set.table!, dataset: set.dataset } }
})
const report = computed(() => {
  const set = outlined.value.find((one) => one.report?.artifact === shown.value)
  return set && { ...set.report!, dataset: set.dataset }
})

/** A row pressed: the outline of `set`'s labelled `key` chosen, and the frame centred on it. */
function show(set: string, key: string) {
  const outline = found.choose(set, key)
  if (outline) viewer.value?.look(outline.box)
}
// An outline chosen shows its run's table, its row marked.
watch(found.chosen, (chosen) => {
  const made = outlined.value.find((one) => one.artifact === chosen?.artifact)?.table
  if (made) below.value = made.artifact
})
</script>

<template>
  <ViewerPage
    ref="viewer"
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
      <div class="below" :class="{ switched: options.length > 1 }">
        <ToggleGroup
          v-if="options.length > 1"
          :model-value="shown"
          :options="options"
          :label="t('outlines.below')"
          @update:model-value="below = $event"
        />
        <!-- Kept as another is shown, with what it measured and counted. -->
        <MeasureTable
          v-show="shown === MEASUREMENTS"
          :drawing="drawing"
          :pixel="pixel"
          :tables="tables"
        />
        <FoundTable
          v-if="table"
          :key="table.table.artifact"
          :table="table.table"
          :chosen="found.chosen.value?.artifact === table.set ? found.label.value : undefined"
          @show="show(table.set, $event)"
        />
        <FoundSummary v-else-if="report" :key="report.artifact" :report="report" />
      </div>
    </template>
  </ViewerPage>
</template>

<style scoped>
/* As tall as the measurements alone were, so that the picture doesn't move as they change; and
 * taller once outlines with a run's table or summary are chosen, for the table's rows under the
 * switch, so that it doesn't move as one is chosen, or another thing is switched to. */
.below {
  display: grid;
  grid-template-rows: minmax(0, 1fr);
  gap: var(--space-2);
  block-size: 11rem;
}

.below.switched {
  grid-template-rows: auto minmax(0, 1fr);
  block-size: 18rem;
}
</style>
