<script setup lang="ts">
// The Power tab (P4.04a): a placeholder until P4.11.
import { useI18n } from 'vue-i18n'
import TabPlaceholder from '../../ui/TabPlaceholder.vue'

const { t } = useI18n()
</script>

<template>
  <TabPlaceholder :title="t('tabs.power.title')" phase="P4.11" />
</template>
