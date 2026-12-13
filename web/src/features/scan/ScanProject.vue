<script setup lang="ts">
// Where a scan goes (P4.07a″): its project, one of the server's or made here in a dialog, and its
// dataset's name. A name the server refuses is refused at the field, in its words, with the
// dialog still open; one made is chosen. The list is read again now and then, as another page or
// an extension may make one.
import { computed, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty, useThings } from '../../api/live'
import type { components } from '../../api/schema'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import NameDialog from '../../ui/NameDialog.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import { useScan } from './store'

type Project = components['schemas']['datasets_projects_value'][number]

/** How often the projects are read, ms. */
const EVERY = 10_000

const { t } = useI18n()
const api = useApi()
const things = useThings()
const scan = useScan()
const { form } = scan
const projects = useProperty('datasets', 'projects', EVERY)

/** The server's, by name; undefined until read. */
const there = computed(() =>
  (projects.state.value?.value as Project[] | undefined)?.map(({ name }) => name),
)
const options = computed(() => (there.value ?? []).map((name) => ({ value: name, label: name })))
// One renamed or deleted since it was chosen is no longer chosen (P4.08a″): a scan can't go there.
watch(
  there,
  (now) => {
    if (now !== undefined && !now.includes(form.project)) form.project = ''
  },
  { immediate: true },
)

/** The choice and the button. A scan to be started with no project chosen says so here, and takes
 * the focus to what can give it one (P4.07b). */
const where = useTemplateRef('where')
const needed = computed(() =>
  scan.unplaced > 0 && form.project === '' ? t('scan.needsProject') : undefined,
)
watch(
  () => scan.unplaced,
  () => where.value?.querySelector<HTMLElement>('button:not(:disabled)')?.focus(),
)

const open = ref(false)

/** Makes the project named, and chooses it. */
async function make(name: string): Promise<void> {
  const made = await act(api, '/datasets/create_project', { name })
  await things.thing('datasets')?.read('projects')
  form.project = made.name
}
</script>

<template>
  <div ref="where" class="where">
    <Field data-field="project" :label="t('scan.project')" :error="needed">
      <Select
        v-model="form.project"
        :options="options"
        :disabled="options.length === 0"
        :placeholder="t(options.length === 0 ? 'scan.noProjects' : 'scan.chooseProject')"
      />
    </Field>
    <Button :label="t('newProject.open')" @click="open = true" />
  </div>
  <Field data-field="name" :label="t('scan.name')" :hint="t('scan.nameHint')">
    <TextField v-model="form.name" />
  </Field>

  <NameDialog
    v-model:open="open"
    data-field="newProject"
    :title="t('newProject.title')"
    :description="t('newProject.about')"
    :label="t('newProject.name')"
    :action="t('newProject.make')"
    :give="make"
  />
</template>

<style scoped>
/* The choice, and the button level with its box, whatever is under it. */
.where {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: start;
  gap: var(--space-2);
}

.where > :deep(.button) {
  margin-block-start: calc(1lh + var(--space-1));
}
</style>
