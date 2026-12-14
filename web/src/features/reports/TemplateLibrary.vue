<script setup lang="ts">
// The templates in the reports page's pane (P4.10d‴), as the recipes are in the Workspace's: Tetera's
// own, read only and marked, then the user's, each with when it changed; each opened at its own
// address, the open one marked by its link; and a new one begun from nothing. Each is made of
// datasets from its row, *Make on…* (P4.10d⁗).
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import IconButton from '../../ui/IconButton.vue'
import { stamp } from '../../ui/time'
import type { Listed } from './library'

const props = defineProps<{
  /** None until they are read. */
  templates: readonly Listed[] | undefined
}>()
const emit = defineEmits<{ begin: []; make: [template: string] }>()
const { t } = useI18n()

const stock = computed(() => props.templates?.filter((one) => one.stock) ?? [])
const yours = computed(() => props.templates?.filter((one) => !one.stock) ?? [])
</script>

<template>
  <section class="library" :aria-label="t('reports.library')">
    <h2>{{ t('reports.library') }}</h2>
    <p v-if="templates === undefined" class="none" role="status">{{ t('reports.reading') }}</p>
    <template v-else>
      <h3>{{ t('reports.stock') }}</h3>
      <ul>
        <li v-for="one in stock" :key="one.name">
          <RouterLink
            :to="{ name: 'reports', params: { template: one.name } }"
            :data-template="one.name"
          >
            <span class="name">{{ one.name }}</span>
            <span class="about">{{ one.summary }}</span>
          </RouterLink>
          <IconButton
            icon="start"
            :label="t('reports.makeNamed', { template: one.name })"
            @click="emit('make', one.name)"
          />
        </li>
      </ul>
      <h3>{{ t('reports.yours') }}</h3>
      <p v-if="yours.length === 0" class="none">{{ t('reports.noneYours') }}</p>
      <ul v-else>
        <li v-for="one in yours" :key="one.name">
          <RouterLink
            :to="{ name: 'reports', params: { template: one.name } }"
            :data-template="one.name"
          >
            <span class="name">{{ one.name }}</span>
            <span v-if="one.changed" class="about">
              {{ t('reports.changed', { time: stamp(new Date(one.changed)) }) }}
            </span>
          </RouterLink>
          <IconButton
            icon="start"
            :label="t('reports.makeNamed', { template: one.name })"
            @click="emit('make', one.name)"
          />
        </li>
      </ul>
    </template>
    <Button class="begin" icon="add" :label="t('reports.begin')" @click="emit('begin')" />
  </section>
</template>

<style scoped>
.library {
  display: grid;
  gap: var(--space-2);
}

h2,
h3 {
  margin: 0;
}

h3 {
  margin-block-start: var(--space-2);
  color: var(--text-muted);
  font-size: var(--font-size-small);
  font-weight: var(--weight-semibold);
}

ul {
  display: grid;
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

a {
  flex: 1;
  min-width: 0;
  display: grid;
  gap: 2px;
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-control);
  color: var(--text);
  text-decoration: none;
}

a:hover {
  background: var(--surface-hover);
}

a[aria-current] {
  background: var(--accent-tint);
  font-weight: var(--weight-semibold);
}

.name {
  overflow-wrap: anywhere;
}

.about {
  color: var(--text-muted);
  font-size: var(--font-size-small);
  font-weight: var(--weight-regular);
}

a[aria-current] .about {
  color: var(--text);
}

.none {
  margin: 0;
  color: var(--text-muted);
}

.begin {
  justify-self: start;
  margin-block-start: var(--space-2);
}
</style>
