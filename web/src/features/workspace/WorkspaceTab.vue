<script setup lang="ts">
// The Workspace tab with a control pane (P4.04a): a placeholder until P4.09 and P4.10.
import { useI18n } from 'vue-i18n'
import TabPlaceholder from '../../ui/TabPlaceholder.vue'

const { t } = useI18n()
</script>

<template>
  <TabPlaceholder :title="t('tabs.workspace.title')" phase="P4.09 and P4.10" pane />
</template>
