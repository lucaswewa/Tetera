<script setup lang="ts">
// *Run on…* (P4.09b): a saved recipe run on datasets chosen from the Gallery's projects, a job
// each, in tiles or whole frames, its colour from each dataset's calibration or as the recipe has
// it. The datasets are read as it opens; a result isn't one, nor a dataset still being written. A
// dataset the server refuses stays chosen, with why; once each has started, it closes.
import { computed, reactive, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act, type Output } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Checkbox from '../../ui/Checkbox.vue'
import Dialog from '../../ui/Dialog.vue'
import Field from '../../ui/Field.vue'
import { stamp } from '../../ui/time'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import { useRuns, type Options } from './runs'

type Dataset = Output<'/datasets/list'>[number]

const props = defineProps<{ recipe: string | undefined }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
const api = useApi()
const runs = useRuns()
const projects = useProperty('datasets', 'projects')

/** Each project's datasets that may be run on, those of a project without any left out; none
 * until read. */
const lists = shallowRef<{ project: string; datasets: Dataset[] }[]>()
const unread = ref<string>()
const chosen = reactive(new Set<string>())
const refused = reactive(new Map<string, string>())
const frames = ref<'tiles' | 'whole'>('tiles')
const colour = ref<Options['colour']>('calibration')
const starting = ref(false)

const runnable = (one: Dataset) => (one.source ?? null) === null && one.complete && one.frames > 0
const names = computed(() =>
  ((projects.state.value?.value ?? []) as { name: string }[]).map(({ name }) => name),
)

let asked = 0
async function read(): Promise<void> {
  const mine = ++asked
  try {
    const all = await Promise.all(
      names.value.map(async (project) => ({
        project,
        datasets: (await act(api, '/datasets/list', { project })).filter(runnable),
      })),
    )
    if (mine !== asked) return
    lists.value = all.filter(({ datasets }) => datasets.length > 0)
    unread.value = undefined
  } catch (e) {
    if (mine === asked) unread.value = e instanceof Error ? e.message : String(e)
  }
}

watch(open, (now) => {
  if (!now) return
  chosen.clear()
  refused.clear()
  lists.value = undefined
  unread.value = undefined
})
// Read as it opens, once the projects are known, and again as they change while it is open.
watch(
  [open, () => projects.state.value?.known === true, () => names.value.join('\n')],
  ([now, known]) => now && known && void read(),
)

function choose(id: string, on: boolean): void {
  if (on) chosen.add(id)
  else chosen.delete(id)
}

const picked = computed(() =>
  (lists.value ?? []).flatMap(({ datasets }) => datasets.filter(({ id }) => chosen.has(id))),
)

async function run(): Promise<void> {
  if (props.recipe === undefined || picked.value.length === 0 || starting.value) return
  starting.value = true
  refused.clear()
  try {
    const why = await runs.start(
      props.recipe,
      picked.value.map(({ id, name }) => ({ id, name })),
      { whole: frames.value === 'whole', colour: colour.value },
    )
    for (const id of [...chosen]) if (!why.has(id)) chosen.delete(id)
    why.forEach((text, id) => refused.set(id, text))
    if (why.size === 0) open.value = false
  } finally {
    starting.value = false
  }
}
</script>

<template>
  <Dialog
    v-model:open="open"
    :title="t('runs.dialog.title', { recipe: recipe ?? '' })"
    :description="t('runs.dialog.description')"
  >
    <div class="run" data-run-dialog>
      <p v-if="unread !== undefined" class="refused" role="alert">
        {{ t('runs.dialog.unread', { why: unread }) }}
      </p>
      <p v-else-if="lists === undefined" role="status">{{ t('runs.dialog.reading') }}</p>
      <p v-else-if="lists.length === 0" class="none">{{ t('runs.dialog.none') }}</p>
      <div v-else class="datasets">
        <fieldset v-for="one in lists" :key="one.project" :data-project="one.project">
          <legend>{{ one.project }}</legend>
          <ul>
            <li v-for="dataset in one.datasets" :key="dataset.id" :data-dataset="dataset.name">
              <label class="pick">
                <Checkbox
                  :model-value="chosen.has(dataset.id)"
                  @update:model-value="choose(dataset.id, $event)"
                />
                <span class="name">{{ dataset.name }}</span>
                <span class="about">
                  {{
                    t('runs.dialog.dataset', {
                      frames: t('runs.dialog.frames', { n: dataset.frames }, dataset.frames),
                      time: stamp(new Date(dataset.created)),
                    })
                  }}
                </span>
              </label>
              <p v-if="refused.has(dataset.id)" class="refused">{{ refused.get(dataset.id) }}</p>
            </li>
          </ul>
        </fieldset>
      </div>
      <Field data-field="frames" :label="t('runs.dialog.framesLabel')">
        <ToggleGroup
          v-model="frames"
          :options="[
            { value: 'tiles', label: t('runs.dialog.tiles') },
            { value: 'whole', label: t('runs.dialog.whole') },
          ]"
        />
      </Field>
      <Field data-field="colour" :label="t('runs.dialog.colourLabel')">
        <ToggleGroup
          v-model="colour"
          :options="[
            { value: 'calibration', label: t('runs.dialog.calibration') },
            { value: 'recipe', label: t('runs.dialog.asRecipe') },
          ]"
        />
      </Field>
      <p v-if="refused.size > 0" class="refused" role="alert">
        {{ t('runs.dialog.refused', { n: refused.size }, refused.size) }}
      </p>
    </div>
    <template #buttons>
      <Button kind="bare" :label="t('overlays.cancel')" @click="open = false" />
      <Button
        kind="primary"
        :label="t('runs.dialog.run', { n: picked.length }, picked.length)"
        :disabled="picked.length === 0 || starting"
        @click="run"
      />
    </template>
  </Dialog>
</template>

<style scoped>
.run {
  display: grid;
  gap: var(--space-4);
}

.datasets {
  display: grid;
  gap: var(--space-3);
  max-block-size: 40vh;
  overflow-y: auto;
}

fieldset {
  margin: 0;
  padding: 0;
  border: none;
}

legend {
  padding: 0;
  font-weight: var(--weight-semibold);
}

ul {
  display: grid;
  gap: var(--space-1);
  margin: var(--space-1) 0 0;
  padding: 0;
  list-style: none;
}

.pick {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-1) var(--space-2);
}

.name {
  overflow-wrap: anywhere;
}

.about,
.none {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

p {
  margin: 0;
}

.refused {
  color: var(--danger);
  font-size: var(--font-size-small);
}
</style>
