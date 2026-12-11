<script setup lang="ts">
// Each tab's boundary (P4.04a). An error thrown in the tab stops it there, unmounted, and said,
// with *Load it again*, which mounts it anew. A tab whose page couldn't be loaded is said too, its *Load it
// again* asking for the page once more (`again`), while the tab shown before it is kept behind,
// hidden (OScope's W2.1).
import { computed, onErrorCaptured, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import Icon from '../../ui/Icon.vue'

/** A tab's page that couldn't be loaded: the tab's name, and why. */
export interface Unloaded {
  readonly tab: string
  readonly message: string
}

const props = defineProps<{ tab: string; unloaded: Unloaded | undefined }>()
const emit = defineEmits<{ again: [] }>()

const { t } = useI18n()
/** What the tab threw, until it is loaded again. */
const broke = ref<string>()

onErrorCaptured((error) => {
  broke.value = error instanceof Error ? error.message : String(error)
  return false
})

const said = computed(() =>
  props.unloaded !== undefined
    ? t('shell.failed.unloaded', { ...props.unloaded })
    : broke.value !== undefined
      ? t('shell.failed.broke', { tab: props.tab, message: broke.value })
      : undefined,
)

function again() {
  if (props.unloaded !== undefined) {
    emit('again')
    return
  }
  broke.value = undefined
}
</script>

<template>
  <div class="tab-boundary">
    <section v-if="said !== undefined" class="failure" role="alert">
      <p><Icon name="failure" /> {{ said }}</p>
      <Button :label="t('shell.failed.again')" @click="again" />
    </section>
    <div v-if="broke === undefined" v-show="unloaded === undefined" class="tab">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.tab-boundary,
.tab {
  block-size: 100%;
}

.failure {
  display: grid;
  justify-items: start;
  gap: var(--space-4);
  max-inline-size: 40rem;
  padding: var(--space-6);
}

.failure p {
  display: flex;
  gap: var(--space-2);
  align-items: start;
}
</style>
