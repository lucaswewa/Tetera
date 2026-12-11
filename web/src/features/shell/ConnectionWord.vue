<script setup lang="ts">
// The connection's state at the rail's foot (P4.04a, ADR-0039), in one word: Waiting, Online,
// Lost or Mismatch, as the rail is 84 px wide (OScope's W2.2 found "Connected" cut short). A polite
// live region: a screen reader hears "The server: Lost".
import { useI18n } from 'vue-i18n'
import { useConnection } from '../../api/connection'

const { t } = useI18n()
const state = useConnection().state
</script>

<template>
  <p class="connection-word" role="status" :data-state="state">
    <span class="visually-hidden">{{ t('shell.connection.server') }}</span>
    {{ t(`shell.connection.${state}`) }}
  </p>
</template>

<style scoped>
.connection-word {
  flex: none;
  padding: var(--space-2) var(--space-1);
  color: var(--text-muted);
  font-size: var(--font-size-small);
  text-align: center;
}

.connection-word:not([data-state='online']) {
  color: var(--text);
  font-weight: var(--weight-semibold);
}
</style>
