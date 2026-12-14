<script setup lang="ts">
// The Settings tab (P4.11a): Tetera's settings that the server keeps, in sections listed beside
// them, each at its own address, `#/settings/<section>`, the System's first. An instrument's tab,
// it has no control pane. Above the section, while a change waits for the next start, the
// restart it needs, with its reasons. The settings are read again after each change they tell
// of, and every 5 s, for an extension's.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { useProperty } from '../../api/live'
import RestartBanner from './RestartBanner.vue'
import SystemSection from './SystemSection.vue'
import { EVERY, SECTIONS, sectionOf, type SettingsView } from './settings'

const { t } = useI18n()
const route = useRoute()
const section = computed(() => sectionOf(route.params.section))
const read = useProperty('settings', 'settings', EVERY)
const view = computed(() => read.state.value?.value as SettingsView | undefined)
const unread = computed(() => read.state.value?.unread)
</script>

<template>
  <section class="settings">
    <h1>{{ t('tabs.settings.title') }}</h1>
    <div class="body">
      <nav :aria-label="t('settings.sections')">
        <ul class="sections">
          <li v-for="one in SECTIONS" :key="one">
            <RouterLink
              :to="{ name: 'settings', params: { section: one } }"
              :aria-current="one === section ? 'page' : undefined"
            >
              {{ t(`settings.section.${one}`) }}
            </RouterLink>
          </li>
        </ul>
      </nav>
      <p v-if="view === undefined && unread !== undefined" class="unread" role="alert">
        {{ t('settings.unread', { why: unread }) }}
      </p>
      <p v-else-if="view === undefined" class="waiting" role="status">
        {{ t('settings.reading') }}
      </p>
      <div v-else class="shown">
        <RestartBanner :reasons="view.restart_needed" />
        <SystemSection v-if="section === 'system'" :view="view" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings {
  display: grid;
  align-content: start;
  gap: var(--space-4);
  padding: var(--space-6);
}

/* The heading takes the focus after a change of tab: its ring is around its words. */
h1 {
  justify-self: start;
}

.body {
  display: grid;
  grid-template-columns: 12rem minmax(0, 1fr);
  gap: var(--space-6);
  align-items: start;
}

.sections {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding: 0;
  list-style: none;
}

.sections a {
  display: block;
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-control);
  color: var(--text);
  text-decoration: none;
}

.sections a:hover {
  background: var(--surface-hover);
}

.sections a[aria-current='page'] {
  background: var(--surface-open);
  color: var(--accent-text);
  font-weight: var(--weight-semibold);
}

.shown {
  display: grid;
  gap: var(--space-6);
  align-content: start;
}

.waiting {
  color: var(--text-muted);
}

.unread {
  color: var(--danger);
}
</style>
