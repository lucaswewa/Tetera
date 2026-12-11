<script setup lang="ts">
// The Gallery tab with a control pane (P4.04a): a placeholder until P4.08.
import { useI18n } from 'vue-i18n'
import TabPlaceholder from '../../ui/TabPlaceholder.vue'

const { t } = useI18n()
</script>

<template>
  <TabPlaceholder :title="t('tabs.gallery.title')" phase="P4.08" pane />
</template>
