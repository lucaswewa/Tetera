<script setup lang="ts">
// The notices' history in the status panel (P4.04b): the last 100, newest first, each with its
// level, as an icon named in words, its text and its time.
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import type { IconName } from '../../ui/icons'
import { useNotices, type Level } from '../../ui/notices'
import { clockTime } from '../../ui/time'

const { t } = useI18n()
const notices = useNotices()

const ICONS: Readonly<Record<Level, IconName>> = {
  info: 'info',
  success: 'success',
  warning: 'warning',
  failure: 'failure',
}
</script>

<template>
  <section class="history">
    <h3>{{ t('history.title') }}</h3>
    <p v-if="notices.history.length === 0" class="none">{{ t('history.none') }}</p>
    <ol v-else>
      <li
        v-for="notice in notices.history"
        :key="notice.id"
        :class="notice.level"
        :data-level="notice.level"
      >
        <span class="icon">
          <Icon :name="ICONS[notice.level]" :label="t(`overlays.levels.${notice.level}`)" />
        </span>
        <span class="text">{{ notice.text }}</span>
        <time :datetime="new Date(notice.at).toISOString()">{{ clockTime(notice.at) }}</time>
      </li>
    </ol>
  </section>
</template>

<style scoped>
.history {
  display: grid;
  gap: var(--space-3);
}

ol {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  gap: var(--space-2);
  align-items: start;
}

.icon {
  display: flex;
  color: var(--stripe);
}

.text {
  overflow-wrap: anywhere;
}

time,
.none {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.info {
  --stripe: var(--accent-text);
}

.success {
  --stripe: var(--success);
}

.warning {
  --stripe: var(--warning);
}

.failure {
  --stripe: var(--danger);
}
</style>
