<script setup lang="ts">
// The projects in the Gallery's pane (P4.08a′), each with how many datasets it has, the chosen one
// marked; and a new one, named in a dialog, which is then chosen.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useThings } from '../../api/live'
import Button from '../../ui/Button.vue'
import NameDialog from '../../ui/NameDialog.vue'
import type { Project } from './datasets'

defineProps<{
  /** None until they are read. */
  projects: readonly Project[] | undefined
  chosen: string | undefined
}>()
const emit = defineEmits<{ choose: [project: string] }>()

const { t } = useI18n()
const api = useApi()
const things = useThings()
const open = ref(false)

async function make(name: string): Promise<void> {
  const made = await act(api, '/datasets/create_project', { name })
  await things.thing('datasets')?.read('projects')
  emit('choose', made.id)
}
</script>

<template>
  <section class="projects">
    <h2>{{ t('datasets.projects') }}</h2>
    <p v-if="projects?.length === 0" class="none">{{ t('datasets.noProjects') }}</p>
    <ul v-else>
      <li v-for="project in projects" :key="project.id">
        <button
          type="button"
          :aria-current="project.id === chosen ? 'true' : undefined"
          :data-project="project.id"
          @click="emit('choose', project.id)"
        >
          <span class="name">{{ project.name }}</span>
          <span class="count">{{ t('datasets.count', project.datasets) }}</span>
        </button>
      </li>
    </ul>
    <Button class="new" :label="t('newProject.open')" @click="open = true" />
    <NameDialog
      v-model:open="open"
      data-field="newProject"
      :title="t('newProject.title')"
      :description="t('newProject.about')"
      :label="t('newProject.name')"
      :action="t('newProject.make')"
      :give="make"
    />
  </section>
</template>

<style scoped>
.projects,
ul {
  display: grid;
  gap: var(--space-2);
}

ul {
  gap: 0;
  margin: 0;
  padding: 0;
  list-style: none;
}

button:not(.new) {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  inline-size: 100%;
  min-block-size: var(--control);
  padding: var(--space-1) var(--space-2);
  border: none;
  border-radius: var(--radius-control);
  background: none;
  color: var(--text);
  font: inherit;
  text-align: start;
  cursor: pointer;
}

button:not(.new):hover {
  background: var(--surface-hover);
}

.name {
  overflow-wrap: anywhere;
}

.count {
  flex: none;
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

button[aria-current] {
  background: var(--accent-tint);
  font-weight: var(--weight-semibold);
}

button[aria-current] .count {
  color: var(--text);
}

.none {
  color: var(--text-muted);
}

.new {
  justify-self: start;
}
</style>
