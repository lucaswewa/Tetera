<script setup lang="ts">
// The Settings tab (P4.11a): Tetera's settings, in sections listed beside them, each at its own
// address, `#/settings/<section>`, the System's first. An instrument's tab, it has no control
// pane. Above the section, while a change waits for the next start, the restart it needs, with
// its reasons. The settings are read again after each change they tell of, and every 5 s, for an
// extension's. The Display section's chooser is the look's, and the Calibration section's wizard
// calibration's, which this feature can't import (ADR-0035): the app gives each, in a slot by the
// section's name (P4.11a′, P4.11b), as are the Extensions section's (P4.11b″) and the Simulator
// section's, listed only when the server describes the simulation Thing (P4.11b′); the camera's
// and the stage's settings are their Things', kept by the server.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { useProperty, useThings } from '../../api/live'
import CameraSection from './CameraSection.vue'
import RestartBanner from './RestartBanner.vue'
import StageSection from './StageSection.vue'
import SystemSection from './SystemSection.vue'
import { EVERY, sectionOf, shownSections, slotted, type SettingsView } from './settings'

const { t } = useI18n()
const route = useRoute()
const things = useThings()
/** The sections listed: the simulator's only when the instrument is simulated. */
const sections = computed(() =>
  shownSections(
    things.described === undefined ? undefined : things.described['simulation'] !== undefined,
  ),
)
const section = computed(() => sectionOf(route.params.section, sections.value))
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
          <li v-for="one in sections" :key="one">
            <RouterLink
              :to="{ name: 'settings', params: { section: one } }"
              :aria-current="one === section ? 'page' : undefined"
            >
              {{ t(`settings.section.${one}`) }}
            </RouterLink>
          </li>
        </ul>
      </nav>
      <div class="shown">
        <RestartBanner v-if="view" :reasons="view.restart_needed" />
        <template v-if="section === 'system'">
          <p v-if="view === undefined && unread !== undefined" class="unread" role="alert">
            {{ t('settings.unread', { why: unread }) }}
          </p>
          <p v-else-if="view === undefined" class="waiting" role="status">
            {{ t('settings.reading') }}
          </p>
          <SystemSection v-else :view="view" />
        </template>
        <section
          v-else-if="slotted(section)"
          :key="section"
          class="slotted"
          :aria-labelledby="`settings-${section}`"
          :data-section="section"
        >
          <h2 :id="`settings-${section}`">{{ t(`settings.section.${section}`) }}</h2>
          <p class="about">{{ t(`settings.${section}.about`) }}</p>
          <slot :name="section" />
        </section>
        <CameraSection v-else-if="section === 'camera'" />
        <StageSection v-else />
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

.waiting,
.about {
  margin: 0;
  color: var(--text-muted);
}

.slotted {
  display: grid;
  gap: var(--space-4);
}

.slotted h2 {
  font-size: var(--font-size-title);
}

.unread {
  color: var(--danger);
}
</style>
