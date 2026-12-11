<script setup lang="ts">
// The Scan workflow tab with a control pane (P4.04a): a placeholder until P4.07.
import { useI18n } from 'vue-i18n'
import TabPlaceholder from '../../ui/TabPlaceholder.vue'

const { t } = useI18n()
</script>

<template>
  <TabPlaceholder :title="t('tabs.scan.title')" phase="P4.07" pane />
</template>
