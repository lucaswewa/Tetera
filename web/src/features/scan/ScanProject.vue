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
import Dialog from '../../ui/Dialog.vue'
import Field from '../../ui/Field.vue'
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

const options = computed(() =>
  ((projects.state.value?.value as Project[] | undefined) ?? []).map(({ name }) => ({
    value: name,
    label: name,
  })),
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
const name = ref('')
const making = ref(false)
/** Why the last name was refused, until another is typed. */
const refused = ref<string>()

function start(): void {
  name.value = ''
  refused.value = undefined
  open.value = true
}

/** Makes the project named, and chooses it. */
async function make(): Promise<void> {
  if (making.value) return
  making.value = true
  try {
    const made = await act(api, '/datasets/create_project', { name: name.value })
    await things.thing('datasets')?.read('projects')
    form.project = made.name
    open.value = false
  } catch (e) {
    refused.value = e instanceof Error ? e.message : String(e)
  } finally {
    making.value = false
  }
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
    <Button :label="t('scan.newProject')" @click="start" />
  </div>
  <Field data-field="name" :label="t('scan.name')" :hint="t('scan.nameHint')">
    <TextField v-model="form.name" />
  </Field>

  <Dialog v-model:open="open" :title="t('scan.makeTitle')" :description="t('scan.makeAbout')">
    <Field data-field="newProject" :label="t('scan.projectName')" :error="refused">
      <TextField v-model="name" @update:model-value="refused = undefined" @keydown.enter="make" />
    </Field>
    <template #buttons>
      <Button :label="t('overlays.cancel')" @click="open = false" />
      <Button kind="primary" :label="t('scan.make')" :disabled="making" @click="make" />
    </template>
  </Dialog>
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
