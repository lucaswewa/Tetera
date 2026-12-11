<script setup lang="ts">
// The Status Indicator (P4.04b), at the rail's foot: the instrument's level as an icon over its
// word, never its colour alone, and the count of notices not yet read. It opens the status
// panel. Each change of the roll-up is raised here as a notice, once.
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import { useNotices } from '../../ui/notices'
import { LOOKS, said, type Known } from './levels'
import { useStatus } from './status'

const props = defineProps<{ open: boolean; unread: number; controls: string }>()
const emit = defineEmits<{ toggle: [] }>()

const { t } = useI18n()
const store = useStatus()
const notices = useNotices()
const look = computed(() => LOOKS[store.level])
const word = computed(() => t(`status.levels.${store.level}`))
const count = computed(() => (props.unread > 99 ? '99+' : String(props.unread)))
/** Its name, read out whole, with what shows in it, as it shows: its level's word, and the
 * count unread (WCAG 2.5.3). */
const name = computed(() => {
  const unread = t('status.unread', { count: count.value }, props.unread)
  return `${t('status.indicator', { level: word.value })}, ${unread}`
})

/** The last level the server said, through any time without one. */
let before: Known | undefined
watch(
  () => store.status,
  (now) => {
    if (now === undefined) return
    const change = said(before, now)
    before = now.level
    if (change === undefined) return
    notices.raise(change.level, t(`status.said.${change.key}`, { why: change.why }))
  },
  { immediate: true },
)
</script>

<template>
  <button
    type="button"
    class="status-indicator"
    :data-level="store.level"
    :aria-expanded="open"
    :aria-controls="controls"
    :aria-label="name"
    @click="emit('toggle')"
  >
    <span class="icon" :style="{ color: look.colour }"><Icon :name="look.icon" large /></span>
    <span class="word">{{ word }}</span>
    <!-- A space before the count: what shows, read together, "Fault 1", is in the name. -->
    <span v-if="unread > 0" class="unread">{{ ` ${count}` }}</span>
  </button>
</template>

<style scoped>
.status-indicator {
  position: relative;
  display: flex;
  flex: none;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  block-size: 64px;
  margin-inline: 6px;
  padding: 0;
  border: none;
  border-radius: var(--radius-raised);
  background: none;
  color: var(--text);
  font-size: var(--font-size-small);
  cursor: pointer;
}

.status-indicator:hover,
.status-indicator[aria-expanded='true'] {
  background: var(--surface-hover);
}

.icon {
  display: flex;
}

.unread {
  position: absolute;
  inset-block-start: 4px;
  inset-inline-end: 10px;
  min-inline-size: 1.25rem;
  padding: 0 var(--space-1);
  border-radius: var(--radius-round);
  background: var(--accent-fill);
  color: var(--accent-on-fill);
  font-size: var(--font-size-small);
  line-height: 1.25rem;
}
</style>
