<script setup lang="ts">
// The status panel (P4.04b), beside the rail: the instrument's subsystems, the jobs (P4.04b′),
// and the notices' history, each notice read while it is open. Its heading takes the focus as it opens; Escape,
// or its close button, closes it (`close`).
import { onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import JobsSection from '../features/jobs/JobsSection.vue'
import NoticeHistory from '../features/notices/NoticeHistory.vue'
import { useUnread } from '../features/notices/unread'
import SubsystemsList from '../features/status/SubsystemsList.vue'
import IconButton from '../ui/IconButton.vue'
import { useNotices } from '../ui/notices'

const props = defineProps<{ id: string }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const unread = useUnread()
const notices = useNotices()
const heading = ref<HTMLElement>()

watch(() => notices.history, unread.readAll, { immediate: true })
onMounted(() => heading.value?.focus())

function key(event: KeyboardEvent) {
  if (event.key !== 'Escape' || event.defaultPrevented) return
  event.preventDefault()
  emit('close')
}
</script>

<template>
  <aside :id="props.id" class="status-panel" :aria-labelledby="`${props.id}-title`" @keydown="key">
    <header>
      <h2 :id="`${props.id}-title`" ref="heading" tabindex="-1">{{ t('status.title') }}</h2>
      <IconButton icon="close" :label="t('status.close')" @click="emit('close')" />
    </header>
    <SubsystemsList />
    <JobsSection />
    <NoticeHistory />
  </aside>
</template>

<style scoped>
.status-panel {
  position: fixed;
  inset-block: 0;
  inset-inline-start: 84px;
  z-index: 2;
  display: grid;
  align-content: start;
  gap: var(--space-6);
  inline-size: 400px;
  max-inline-size: calc(100vw - 84px);
  overflow-y: auto;
  padding: var(--space-6);
  border-inline-end: var(--hairline) solid var(--line-hairline);
  background: var(--surface-raised);
}

header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

h2 {
  justify-self: start;
}
</style>
