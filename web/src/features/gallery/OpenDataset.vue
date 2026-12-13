<script setup lang="ts">
// A dataset at its own address (P4.08a″): all the server knows of it, read again as it changes: what
// it holds, the instrument as it was, its frames by the page, its files and artifacts, its results,
// and for a result, where it came from. It is renamed, exported (P4.08c′) and deleted here. Its
// project is chosen as it opens, as the address doesn't name it.
import { computed, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import Button from '../../ui/Button.vue'
import { bytes } from '../../ui/bytes'
import NameDialog from '../../ui/NameDialog.vue'
import { stamp } from '../../ui/time'
import DatasetExport from './DatasetExport.vue'
import DatasetFiles from './DatasetFiles.vue'
import DatasetOrigin from './DatasetOrigin.vue'
import DatasetThumbnail from './DatasetThumbnail.vue'
import DeleteDialog from './DeleteDialog.vue'
import { figures } from './details'
import FrameTable from './FrameTable.vue'
import JsonFacts from './JsonFacts.vue'
import { useReading } from '../../api/reading'

const props = defineProps<{ dataset: string }>()
const emit = defineEmits<{ in: [project: string]; deleted: [] }>()

const { t, te } = useI18n()
const api = useApi()

const { value: all, unread } = useReading(
  () => props.dataset,
  async (signal) => {
    const id = props.dataset
    const [got, artifacts, results] = await Promise.all([
      act(api, '/datasets/get', { id }, { signal }),
      act(api, '/datasets/artifacts', { id }, { signal }),
      act(api, '/pipeline/results', { dataset: id }, { signal }),
    ])
    return { ...got, artifacts, results }
  },
  // Its own, its results', and its project's, whose name it has.
  {
    bears: ({ dataset, source }) =>
      dataset === props.dataset || source === props.dataset || !dataset,
  },
)
watch(all, (now) => now && emit('in', now.info.project))

const facts = computed<[string, string][]>(() => {
  if (all.value === undefined) return []
  const { info, metadata } = all.value
  const { spec } = metadata
  const { kind, ...more } = spec.format
  return [
    ['kind', te(`datasets.kinds.${info.kind}`) ? t(`datasets.kinds.${info.kind}`) : info.kind],
    ['madeAt', stamp(new Date(info.created))],
    ['frames', String(info.frames)],
    ['pixels', `${spec.width} × ${spec.height}`],
    ['format', t(`dataset.formats.${kind}`, more)],
    ['pixelSize', spec.pixel_size_um > 0 ? `${figures(spec.pixel_size_um)} µm` : ''],
    ['zStep', spec.z_step_um ? `${figures(spec.z_step_um)} µm` : ''],
    ['interval', spec.interval_s > 0 ? `${figures(spec.interval_s)} s` : ''],
    ['size', bytes(info.bytes)],
    ['id', info.id],
  ].filter((one): one is [string, string] => one[1] !== '')
})

const renaming = ref(false)
const rename = async (name: string) => {
  await act(api, '/datasets/rename', { id: props.dataset, name })
}
const deleting = useTemplateRef('deleting')
</script>

<template>
  <section
    class="open"
    tabindex="-1"
    data-open
    :aria-label="all?.info.name ?? t('datasets.opening')"
    :aria-busy="all === undefined && !unread"
  >
    <p>
      <a href="#/gallery">{{
        all ? t('datasets.back', { project: all.info.project }) : t('datasets.backToAll')
      }}</a>
    </p>
    <p v-if="unread" class="unread" role="alert">{{ t('datasets.unopened', { why: unread }) }}</p>
    <template v-if="all">
      <header>
        <h2>{{ all.info.name }}</h2>
        <a v-if="all.info.frames > 0" class="view" :href="`#/gallery/${dataset}/view/1`">{{
          t('dataset.view')
        }}</a>
        <Button :label="t('dataset.rename')" @click="renaming = true" />
        <Button
          kind="danger"
          :label="t('dataset.delete.open')"
          @click="deleting?.ask('dataset', all.info)"
        />
      </header>
      <div class="holds">
        <DatasetThumbnail :key="dataset" :dataset />
        <dl class="facts">
          <template v-for="[name, value] in facts" :key="name">
            <dt>{{ t(`dataset.${name}`) }}</dt>
            <dd :data-fact="name">{{ value }}</dd>
          </template>
        </dl>
      </div>
      <DatasetOrigin v-if="all.metadata.derived" :derived="all.metadata.derived" />
      <section v-if="all.results.length > 0" class="part" data-results>
        <h3>{{ t('dataset.results') }}</h3>
        <ul>
          <li v-for="one in all.results" :key="one.dataset.id">
            <a :href="`#/gallery/${one.dataset.id}`">{{ one.dataset.name }}</a>
            <span class="about">{{
              t('dataset.result', { output: one.output, recipe: one.provenance.recipe.name })
            }}</span>
          </li>
        </ul>
        <a :href="`#/results/${dataset}`">{{ t('dataset.inWorkspace') }}</a>
      </section>
      <DatasetFiles :dataset :files="all.files" :artifacts="all.artifacts" />
      <DatasetExport :dataset :frames="all.info.frames" :artifacts="all.artifacts" />
      <FrameTable :key="dataset" :dataset :frames="all.info.frames" />
      <details class="part">
        <summary>{{ t('dataset.instrument') }}</summary>
        <JsonFacts :value="all.metadata.spec.instrument" />
      </details>
    </template>
    <NameDialog
      v-model:open="renaming"
      data-field="rename"
      :title="t('dataset.renameTitle')"
      :description="t('dataset.renameAbout')"
      :label="t('newProject.name')"
      :action="t('dataset.renameDo')"
      :from="all?.info.name"
      :give="rename"
    />
    <DeleteDialog ref="deleting" @deleted="emit('deleted')" />
  </section>
</template>

<style scoped src="./facts.css"></style>
<style scoped src="./parts.css"></style>
<style scoped>
.open {
  display: grid;
  align-content: start;
  gap: var(--space-6);
  /* Given the focus as it opens, it is scrolled to with the space over it. */
  scroll-margin-block-start: var(--space-6);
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

.view {
  padding: 0 var(--space-2);
  font-weight: var(--weight-semibold);
}

.holds {
  display: grid;
  grid-template-columns: 20rem minmax(0, 1fr);
  align-items: start;
  gap: var(--space-6);
}

summary {
  font-size: var(--font-size-title);
  cursor: pointer;
}
</style>
