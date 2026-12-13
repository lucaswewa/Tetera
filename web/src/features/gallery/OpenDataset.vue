<script setup lang="ts">
// A dataset at its own address (P4.08a′): its name and its thumbnail, and the way back to its
// project, which is chosen as it opens, as the address doesn't name it. Its details come with
// P4.08a″.
import { ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import type { Dataset } from './datasets'
import DatasetThumbnail from './DatasetThumbnail.vue'

const props = defineProps<{ dataset: string }>()
const emit = defineEmits<{ in: [project: string] }>()

const { t } = useI18n()
const api = useApi()
const info = shallowRef<Dataset>()
const unread = ref<string>()

watch(
  () => props.dataset,
  async (id, _, gone) => {
    const stop = new AbortController()
    gone(() => stop.abort())
    info.value = undefined
    unread.value = undefined
    try {
      const got = await act(api, '/datasets/get', { id }, { signal: stop.signal })
      if (stop.signal.aborted) return
      info.value = got.info
      emit('in', got.info.project)
    } catch (e) {
      if (!stop.signal.aborted) unread.value = e instanceof Error ? e.message : String(e)
    }
  },
  { immediate: true },
)
</script>

<template>
  <section
    class="open"
    tabindex="-1"
    data-open
    :aria-label="info?.name ?? t('datasets.opening')"
    :aria-busy="info === undefined && !unread"
  >
    <p>
      <a href="#/gallery">{{
        info ? t('datasets.back', { project: info.project }) : t('datasets.backToAll')
      }}</a>
    </p>
    <p v-if="unread" class="unread" role="alert">{{ t('datasets.unopened', { why: unread }) }}</p>
    <template v-else-if="info">
      <h2>{{ info.name }}</h2>
      <DatasetThumbnail :dataset="info.id" class="large" />
      <p class="coming">{{ t('tabs.coming', { phase: 'P4.08a″' }) }}</p>
    </template>
  </section>
</template>

<style scoped>
.open {
  display: grid;
  align-content: start;
  justify-items: start;
  gap: var(--space-4);
}

a {
  color: var(--accent-text);
}

.large {
  inline-size: 20rem;
}

.coming {
  color: var(--text-muted);
}

.unread {
  color: var(--danger);
}
</style>
