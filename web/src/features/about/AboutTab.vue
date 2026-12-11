<script setup lang="ts">
// The About tab (P4.04a): a placeholder until P4.11.
import { useI18n } from 'vue-i18n'
import TabPlaceholder from '../../ui/TabPlaceholder.vue'

const { t } = useI18n()
</script>

<template>
  <TabPlaceholder :title="t('tabs.about.title')" phase="P4.11" />
</template>
