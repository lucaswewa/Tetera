<script setup lang="ts">
// What may spoil the scan (P4.07a″), under what it will take: no objective fitted, a pixel size
// that nobody measured, less room on the disk than it needs. Each shows while its cause lasts. A
// live region, there before its first, so each is heard as it comes.
import { useI18n } from 'vue-i18n'
import { bytes } from '../../ui/bytes'
import Icon from '../../ui/Icon.vue'
import type { Warning } from './warnings'

defineProps<{ warnings: readonly Warning[] }>()
const { t } = useI18n()

function said(warning: Warning): string {
  if (warning.about === 'disk') {
    return t('scan.warnings.disk', { needs: bytes(warning.needs), free: bytes(warning.free) })
  }
  return warning.about === 'nominal'
    ? t('scan.warnings.nominal', { objective: warning.objective })
    : t('scan.warnings.objective')
}
</script>

<template>
  <div role="status" class="warnings" data-warnings>
    <p v-for="warning in warnings" :key="warning.about" :data-warning="warning.about">
      <Icon name="warning" />
      <span>
        {{ said(warning) }}
        <a v-if="warning.about === 'objective'" href="#/control">{{
          t('scan.warnings.control')
        }}</a>
      </span>
    </p>
  </div>
</template>

<style scoped>
p {
  display: flex;
  align-items: start;
  gap: var(--space-2);
  margin: var(--space-3) 0 0;
}

.warnings :deep(.icon) {
  flex: none;
  color: var(--warning);
}
</style>
