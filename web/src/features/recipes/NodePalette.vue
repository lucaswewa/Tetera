<script setup lang="ts">
// The nodes a step may run (P4.09a′), opened under *Add a step*: each node once, at its latest
// version, searched by its id or what it does. One the server can't run says why, and can't be
// chosen. Up and Down move between the search and the nodes; Escape closes it.
import { computed, ref, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import Field from '../../ui/Field.vue'
import TextField from '../../ui/TextField.vue'
import { entryOf, type Catalogue } from './ports'

const props = defineProps<{ catalogue: Catalogue }>()
const emit = defineEmits<{ choose: [node: string]; close: [] }>()
const { t } = useI18n()
const query = ref('')
const root = useTemplateRef('root')

/** Each node once, at its latest version, by its id. */
const nodes = computed(() =>
  [...new Set(props.catalogue.map(({ id }) => id))]
    .map((id) => entryOf(props.catalogue, { node: id })!)
    .sort((a, b) => a.id.localeCompare(b.id)),
)
const shown = computed(() => {
  const words = query.value.trim().toLowerCase()
  return nodes.value.filter(
    ({ id, summary }) => id.toLowerCase().includes(words) || summary.toLowerCase().includes(words),
  )
})

/** The focus moved `by` one along the search and the nodes that can be chosen. */
function step(by: 1 | -1): void {
  const all = [...(root.value?.querySelectorAll<HTMLElement>('input, button:not(:disabled)') ?? [])]
  const at = all.indexOf(document.activeElement as HTMLElement)
  all[at + by]?.focus()
}
</script>

<template>
  <div
    ref="root"
    class="palette"
    role="group"
    :aria-label="t('recipes.palette.title')"
    @keydown.down.prevent="step(1)"
    @keydown.up.prevent="step(-1)"
    @keydown.esc.stop="emit('close')"
  >
    <p class="about">{{ t('recipes.palette.about') }}</p>
    <Field :label="t('recipes.palette.search')">
      <TextField v-model="query" />
    </Field>
    <p v-if="shown.length === 0" class="none" role="status">{{ t('recipes.palette.none') }}</p>
    <ul v-else>
      <li v-for="entry in shown" :key="entry.id">
        <button
          type="button"
          :data-node="entry.id"
          :disabled="Boolean(entry.unavailable)"
          @click="emit('choose', entry.id)"
        >
          <code>{{ entry.id }}</code>
          <span class="summary">{{ entry.summary }}</span>
          <span v-if="entry.unavailable" class="why">
            {{ t('recipes.palette.unavailable', { why: entry.unavailable }) }}
          </span>
        </button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.palette {
  display: grid;
  gap: var(--space-2);
  padding: var(--space-3);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-control);
  background: var(--surface-raised);
}

.about,
.none {
  margin: 0;
  color: var(--text-muted);
}

ul {
  display: grid;
  max-block-size: 20rem;
  margin: 0;
  padding: 0;
  overflow-y: auto;
  list-style: none;
}

button {
  display: grid;
  inline-size: 100%;
  gap: var(--space-1);
  padding: var(--space-2);
  border: none;
  border-radius: var(--radius-control);
  background: none;
  color: var(--text);
  font: inherit;
  text-align: start;
  cursor: pointer;
}

button:hover:not(:disabled) {
  background: var(--surface-hover);
}

button:disabled {
  cursor: not-allowed;
}

.summary,
.why {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}
</style>
