<script setup lang="ts">
// The Scan tab's page (P4.07c′): Tetera's own scan, or something an extension offers, whichever is
// chosen at the top of its pane. Composed here, as neither feature knows the other.
import ScanTab from '../features/scan/ScanTab.vue'
import ScanChoice from '../features/workflows/ScanChoice.vue'
import { useOffers } from '../features/workflows/useOffers'
import WorkflowTab from '../features/workflows/WorkflowTab.vue'

const { offers, offer } = useOffers()
</script>

<template>
  <WorkflowTab v-if="offer" :key="offer.key" :offer="offer">
    <template #what><ScanChoice :offers="offers" /></template>
  </WorkflowTab>
  <ScanTab v-else>
    <template #what><ScanChoice :offers="offers" /></template>
  </ScanTab>
</template>
