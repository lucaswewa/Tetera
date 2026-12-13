<script setup lang="ts">
// The Gallery tab (P4.08a′): the projects in its pane, and beside them the chosen one's datasets as
// cards, or, at a dataset's own address, that one. The project chosen is the one last chosen, or
// the open dataset's, or the first. The cards are kept behind an open dataset, as they were, and
// the focus goes with what is shown: to the dataset as it opens, and back to its card.
import { computed, nextTick, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import PaneLayout from '../../ui/PaneLayout.vue'
import OpenDataset from './OpenDataset.vue'
import ProjectDatasets from './ProjectDatasets.vue'
import ProjectList from './ProjectList.vue'
import { useGallery } from './store'
import { useProjects } from './useDatasets'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const gallery = useGallery()
const projects = useProjects()

/** The dataset whose address this is, if it is one's. */
const dataset = computed(() => String(route.params.dataset ?? '') || undefined)
const chosen = computed(
  () => projects.value?.find(({ id }) => id === gallery.project) ?? projects.value?.[0],
)

function choose(project: string): void {
  gallery.project = project
  if (dataset.value !== undefined) void router.push({ name: 'gallery' })
}

/** The name of the project of the dataset just opened, until that project is chosen: the projects
 * may be read after it. */
const opened = ref<string>()
watch([opened, projects], () => {
  const found = projects.value?.find(({ name }) => name === opened.value)
  if (found === undefined) return
  gallery.project = found.id
  opened.value = undefined
})

const view = useTemplateRef('view')
watch(dataset, async (now, before) => {
  if (view.value?.contains(document.activeElement) !== true) return
  await nextTick()
  if (now === undefined) {
    view.value.querySelector<HTMLElement>(`[data-dataset="${before}"]`)?.focus()
  } else if (before === undefined) {
    view.value.querySelector<HTMLElement>('[data-open]')?.focus()
  }
})
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.gallery.title') }}</h1>
      <ProjectList :projects="projects" :chosen="chosen?.id" @choose="choose" />
    </template>
    <div ref="view">
      <OpenDataset
        v-if="dataset"
        :dataset="dataset"
        @in="opened = $event"
        @deleted="router.push({ name: 'gallery' })"
      />
      <ProjectDatasets v-if="chosen" v-show="!dataset" :project="chosen" />
    </div>
  </PaneLayout>
</template>
