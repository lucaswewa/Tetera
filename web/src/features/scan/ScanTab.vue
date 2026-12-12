<script setup lang="ts">
// The Scan workflow tab (P4.07a): the scan's form, and beside it, so it stays in sight however
// long the form is, what the scan will take: the server's plan. It is asked as the tab opens, and
// again 300 ms after the last change to anything it is made from: the form, where the stage is,
// the objective, its pixel size, the live view's exposure, and the server, back after being lost.
// Its map is P4.07a′'s.
import { computed, onMounted, onScopeDispose, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useCalibration } from '../../api/calibration'
import { useConnection } from '../../api/connection'
import { useProperty } from '../../api/live'
import type { components } from '../../api/schema'
import { CAPABILITIES_EVERY, type Capabilities, type Position } from '../../api/stage'
import PaneLayout from '../../ui/PaneLayout.vue'
import { isPlaced, place, request } from './form'
import PlanLine from './PlanLine.vue'
import ScanForm from './ScanForm.vue'
import { useScan } from './store'

type Configured = components['schemas']['camera_configured_value']

const { t } = useI18n()
const scan = useScan()
const connection = useConnection()
const position = useProperty('stage', 'position')
const capabilities = useProperty('stage', 'capabilities', CAPABILITIES_EVERY)
const camera = useProperty('camera', 'configured')
const { objective, geometry } = useCalibration()

const at = computed(() => position.state.value?.value as Position | undefined)
const caps = computed(() => capabilities.state.value?.value as Capabilities | undefined)

watch(
  [at, caps],
  ([now, known]) => {
    if (now !== undefined && known !== undefined) place(scan.form, now, known)
  },
  { immediate: true },
)

watch(
  () =>
    JSON.stringify([
      request(scan.form),
      scan.unsettled.size > 0,
      at.value,
      objective.value?.name,
      geometry.value?.camera_to_stage,
      (camera.state.value?.value as Configured | null | undefined)?.exposure,
      connection.state.value === 'online',
    ]),
  () => scan.askSoon(),
)
onMounted(() => void scan.ask())
onScopeDispose(() => scan.stop())
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.scan.title') }}</h1>
      <p v-if="at === undefined || caps === undefined || !isPlaced(scan.form)" class="waiting">
        {{ t('scan.waiting') }}
      </p>
      <ScanForm v-else :at="at" :caps="caps" />
    </template>
    <div class="planned">
      <PlanLine />
      <p class="waiting">{{ t('scan.map') }}</p>
    </div>
  </PaneLayout>
</template>

<style scoped>
.planned {
  display: grid;
  justify-items: start;
  gap: var(--space-4);
}

.waiting {
  color: var(--text-muted);
}
</style>
