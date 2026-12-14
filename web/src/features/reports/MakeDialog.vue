<script setup lang="ts">
// *Make on…* (P4.10d⁗): a saved template made of datasets chosen from the Gallery's projects, a
// report each, as *Run on…* runs a recipe (P4.09b). A result may be chosen, as a recognition's
// summary is of one; a dataset still being written, or with no frames, may not. The datasets are
// read as it opens, each followed by its results, which the projects' lists don't hold. One the
// server refuses stays chosen, with why; once each has started, it closes.
import { computed, reactive, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act, type Output } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Checkbox from '../../ui/Checkbox.vue'
import Dialog from '../../ui/Dialog.vue'
import { stamp } from '../../ui/time'
import { useMade } from './made'

type Dataset = Output<'/datasets/list'>[number]

const props = defineProps<{ template: string | undefined }>()
const open = defineModel<boolean>('open', { required: true })
const { t } = useI18n()
const api = useApi()
const made = useMade()
const projects = useProperty('datasets', 'projects')

/** Each project's datasets that a report may be made of, each followed by its results, those of a
 * project without any left out; none until read. */
const lists = shallowRef<{ project: string; datasets: Dataset[] }[]>()
const unread = ref<string>()
const chosen = reactive(new Set<string>())
const refused = reactive(new Map<string, string>())
const starting = ref(false)

const makeable = (one: Dataset) => one.complete && one.frames > 0
const names = computed(() =>
  ((projects.state.value?.value ?? []) as { name: string }[]).map(({ name }) => name),
)

let asked = 0
async function read(): Promise<void> {
  const mine = ++asked
  try {
    const all = await Promise.all(
      names.value.map(async (project) => {
        const listed = (await act(api, '/datasets/list', { project })).filter(makeable)
        const withResults = await Promise.all(
          listed.map(async (one) => [
            one,
            ...(await act(api, '/pipeline/results', { dataset: one.id }))
              .map(({ dataset }) => dataset)
              .filter(makeable),
          ]),
        )
        return { project, datasets: withResults.flat() }
      }),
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

async function make(): Promise<void> {
  const template = props.template
  if (template === undefined || picked.value.length === 0 || starting.value) return
  starting.value = true
  refused.clear()
  try {
    for (const { id, name } of picked.value) {
      try {
        await made.start(template, { id, name })
        chosen.delete(id)
      } catch (e) {
        refused.set(id, e instanceof Error ? e.message : String(e))
      }
    }
    if (refused.size === 0) open.value = false
  } finally {
    starting.value = false
  }
}
</script>

<template>
  <Dialog
    v-model:open="open"
    :title="t('reports.make.title', { template: template ?? '' })"
    :description="t('reports.make.description')"
  >
    <div class="make" data-make-dialog>
      <p v-if="unread !== undefined" class="refused" role="alert">
        {{ t('reports.make.unread', { why: unread }) }}
      </p>
      <p v-else-if="lists === undefined" role="status">{{ t('reports.make.reading') }}</p>
      <p v-else-if="lists.length === 0" class="none">{{ t('reports.make.none') }}</p>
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
                    t(dataset.source ? 'reports.make.result' : 'reports.make.dataset', {
                      frames: t('reports.make.frames', { n: dataset.frames }, dataset.frames),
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
      <p v-if="refused.size > 0" class="refused" role="alert">
        {{ t('reports.make.refused', { n: refused.size }, refused.size) }}
      </p>
    </div>
    <template #buttons>
      <Button kind="bare" :label="t('overlays.cancel')" @click="open = false" />
      <Button
        kind="primary"
        :label="t('reports.make.make', { n: picked.length }, picked.length)"
        :disabled="picked.length === 0 || starting"
        @click="make"
      />
    </template>
  </Dialog>
</template>

<style scoped>
.make {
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
  cursor: pointer;
}

.name {
  overflow-wrap: anywhere;
}

.about {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

.refused {
  margin: 0;
  color: var(--danger);
  font-size: var(--font-size-small);
}

.none {
  margin: 0;
  color: var(--text-muted);
}
</style>
