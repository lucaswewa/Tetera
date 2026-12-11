<script setup lang="ts">
// The Control and Live View tab with a control pane (P4.04a): a placeholder until P4.05 and P4.06.
import { useI18n } from 'vue-i18n'
import TabPlaceholder from '../../ui/TabPlaceholder.vue'

const { t } = useI18n()
</script>

<template>
  <TabPlaceholder :title="t('tabs.control.title')" phase="P4.05 and P4.06" pane />
</template>
