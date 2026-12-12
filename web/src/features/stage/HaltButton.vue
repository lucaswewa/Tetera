<script setup lang="ts">
// Halt (P4.06b): stops whatever the stage is doing. Never disabled, and pinned at the foot of the
// pane by the tab, so it never scrolls away; the server never refuses it, so a failure, the
// server not reached, is a notice.
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'

const { t } = useI18n()
const api = useApi()
const notices = useNotices()

async function halt(): Promise<void> {
  try {
    await act(api, '/stage/halt', null)
  } catch (e) {
    notices.refused(e)
  }
}
</script>

<template>
  <div class="halt" data-halt>
    <Button :label="t('stage.halt')" kind="danger" icon="halt" @click="halt" />
  </div>
</template>

<style scoped>
.halt {
  position: sticky;
  inset-block-end: 0;
  padding-block: var(--space-2);
  background: var(--surface-pane);
}

.halt :deep(.button) {
  inline-size: 100%;
}
</style>
