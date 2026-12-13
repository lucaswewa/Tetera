<script setup lang="ts">
// A project's datasets in the Gallery (P4.08a′): searched by name and kind, sorted, and shown as
// cards, their places held while they are read; and what to do when there are none. Pictures
// dropped on it, or chosen, are imported into it (P4.08c′), each listed until put away.
import { computed, ref, toRef, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import NameDialog from '../../ui/NameDialog.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import DatasetCards from './DatasetCards.vue'
import DeleteDialog from './DeleteDialog.vue'
import { found, SORTS, type Dataset, type Project, type Sort } from './datasets'
import ImportList from './ImportList.vue'
import { useImports, type Job } from './imports'
import { useGallery } from './store'
import { useDatasets } from './useDatasets'

/** The most places held while the datasets are read: more than a window shows. */
const PLACES = 24

const props = defineProps<{ project: Project }>()
const { t, te } = useI18n()
const gallery = useGallery()
const { datasets, unread, read } = useDatasets(toRef(props, 'project'))

/** An extension's workflow may give a kind of its own, said as it is. */
const kind = (one: Dataset) =>
  te(`datasets.kinds.${one.kind}`) ? t(`datasets.kinds.${one.kind}`) : one.kind
const shown = computed(() => found(datasets.value ?? [], gallery.search, gallery.sort, kind))
const sorts = computed(() => SORTS.map((value) => ({ value, label: t(`datasets.sorts.${value}`) })))
const sort = computed({
  get: () => gallery.sort as string,
  set: (value) => (gallery.sort = value as Sort),
})

const api = useApi()
const renaming = ref(false)
const rename = async (name: string) => {
  await act(api, '/datasets/rename_project', { id: props.project.id, name })
}
const deleting = useTemplateRef('deleting')

/** The pictures the server imports, by their files' names: chosen, the others are greyed. */
const PICTURES = '.png,.tif,.tiff,.jpg,.jpeg,image/png,image/tiff,image/jpeg'
const imports = useImports()
const mine = computed(() => imports.of(props.project.name))
const active = useProperty('jobs', 'active')
watch(
  () => active.state.value?.value as Job[] | undefined,
  (now) => now && imports.follow(now),
  { immediate: true },
)
const choosing = useTemplateRef('choosing')
const bring = (files: FileList | null | undefined) => {
  if (files) imports.bring(props.project.name, [...files])
}
const chosen = (event: Event) => {
  const input = event.target as HTMLInputElement
  bring(input.files)
  input.value = ''
}
/** Whether files are held over the datasets, about to be dropped. */
const over = ref(false)
const holdsFiles = (event: DragEvent) => event.dataTransfer?.types.includes('Files') === true
const dragged = (event: DragEvent) => {
  if (!holdsFiles(event)) return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'copy'
  over.value = true
}
const left = (event: DragEvent) => {
  const into = event.relatedTarget as Node | null
  if (!(event.currentTarget as Element).contains(into)) over.value = false
}
const dropped = (event: DragEvent) => {
  over.value = false
  if (!holdsFiles(event)) return
  event.preventDefault()
  bring(event.dataTransfer?.files)
}

/** What is here, in words: how many, or why none. */
const said = computed(() => {
  const all = datasets.value
  if (all === undefined) return unread.value === undefined ? t('datasets.reading') : undefined
  if (all.length === 0) return t('datasets.empty')
  if (shown.value.length === 0) return t('datasets.noMatch')
  return shown.value.length === all.length
    ? t('datasets.count', all.length)
    : t('datasets.matching', { n: shown.value.length, of: all.length })
})
</script>

<template>
  <section
    class="datasets"
    :data-over="over || undefined"
    @dragenter="dragged"
    @dragover="dragged"
    @dragleave="left"
    @drop="dropped"
  >
    <header>
      <h2>{{ project.name }}</h2>
      <Button kind="primary" :label="t('imports.choose')" @click="choosing?.click()" />
      <input
        ref="choosing"
        class="chooser"
        type="file"
        multiple
        :accept="PICTURES"
        tabindex="-1"
        aria-hidden="true"
        data-choose
        @change="chosen"
      />
      <Button :label="t('dataset.rename')" @click="renaming = true" />
      <Button
        kind="danger"
        :label="t('dataset.delete.open')"
        @click="deleting?.ask('project', project)"
      />
    </header>
    <div v-if="datasets === undefined || datasets.length > 0" class="find">
      <Field data-field="search" :label="t('datasets.search')">
        <TextField v-model="gallery.search" />
      </Field>
      <Field data-field="sort" :label="t('datasets.sort')">
        <Select v-model="sort" :options="sorts" />
      </Field>
    </div>
    <p v-if="unread" class="unread" role="alert">
      {{ t('datasets.unread', { why: unread }) }}
      <Button :label="t('datasets.again')" @click="read" />
    </p>
    <p class="hint">{{ over ? t('imports.drop') : t('imports.hint') }}</p>
    <ImportList :imports="mine" />
    <p class="said" role="status">{{ said }}</p>
    <ul v-if="datasets === undefined && !unread" class="cards" aria-hidden="true" data-places>
      <li v-for="place in Math.min(project.datasets, PLACES)" :key="place" class="card">
        <span class="place" />
      </li>
    </ul>
    <DatasetCards
      v-else
      :datasets="shown"
      :kind="kind"
      @remove="(one) => deleting?.ask('dataset', one)"
    />
    <NameDialog
      v-model:open="renaming"
      data-field="renameProject"
      :title="t('dataset.renameProjectTitle')"
      :description="t('dataset.renameProjectAbout')"
      :label="t('newProject.name')"
      :action="t('dataset.renameDo')"
      :from="project.name"
      :give="rename"
    />
    <DeleteDialog ref="deleting" />
  </section>
</template>

<style scoped src="./cards.css"></style>
<style scoped>
.datasets {
  display: grid;
  align-content: start;
  gap: var(--space-4);
}

header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}

h2 {
  flex: 1;
  overflow-wrap: anywhere;
}

.find {
  display: grid;
  grid-template-columns: minmax(0, 20rem) minmax(0, 12rem);
  gap: var(--space-4);
}

.said,
.hint {
  color: var(--text-muted);
}

.hint {
  font-size: var(--font-size-small);
}

.chooser {
  display: none;
}

/* Files held over the datasets: the whole section is where they go. */
.datasets[data-over] {
  outline: var(--hairline) dashed var(--accent-fill);
  outline-offset: var(--space-2);
  border-radius: var(--radius-control);
}

.unread {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
  color: var(--danger);
}

/* As tall as a thumbnail and a card's three lines. */
.place {
  aspect-ratio: 3 / 2;
  margin-block-end: calc(3lh + 3 * var(--space-1));
  border-radius: var(--radius-control);
  background: var(--surface-open);
}
</style>
