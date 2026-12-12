<script setup lang="ts">
// Halt (P4.06b, P4.06b′): stops whatever the stage is doing, by the button or by Escape while the
// tab is open, outside a field and the like (`keys.ts`). Never disabled, and pinned at the foot
// of the pane by the tab, so it never scrolls away; a failure is a notice (`halt.ts`).
import { onBeforeUnmount, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import { useHalt } from './halt'
import { stageKey } from './keys'

const { t } = useI18n()
const halt = useHalt()

function key(event: KeyboardEvent): void {
  if (stageKey(event) !== 'halt') return
  event.preventDefault()
  void halt()
}

onMounted(() => window.addEventListener('keydown', key))
onBeforeUnmount(() => window.removeEventListener('keydown', key))
</script>

<template>
  <div class="halt" data-halt>
    <Button
      :label="t('stage.halt')"
      kind="danger"
      icon="halt"
      aria-keyshortcuts="Escape"
      @click="halt"
    />
  </div>
</template>

<style scoped>
.halt {
  position: sticky;
  inset-block-end: 0;
  padding-block: var(--space-2);
  background: var(--surface-pane);
  /* The pane's padding below it, filled, so nothing scrolls into view beneath it. */
  box-shadow: 0 var(--space-6) 0 var(--surface-pane);
}

.halt :deep(.button) {
  inline-size: 100%;
}
</style>
