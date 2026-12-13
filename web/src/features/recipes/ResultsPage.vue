<script setup lang="ts">
// A dataset's results (P4.09b), at `#/results/<dataset>`, the Workspace's: by the run that made
// them, the newest first, read again as they change. Each run with its outputs, each opened in the
// viewer or in the Gallery, where it came from, its values as a table (P4.09b′), and *Run again*:
// the recipe by its name, as it is saved now, on the same dataset, in the same tiles or whole
// frames, which says what has changed in it since. A run of this session that found its results
// there already says so. Two runs compared.
import { computed, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { ApiError } from '../../api/errors'
import { useProperty } from '../../api/live'
import { useReading } from '../../api/reading'
import Button from '../../ui/Button.vue'
import Icon from '../../ui/Icon.vue'
import { stamp } from '../../ui/time'
import { changes } from './compare'
import type { Recipe } from './recipe'
import RecipeRuns from './RecipeRuns.vue'
import ResultTable from './ResultTable.vue'
import RunProvenance from './RunProvenance.vue'
import RunsCompared from './RunsCompared.vue'
import { batchOf, byRun, optionsOf, useRuns, type Job, type Ran } from './runs'

const props = defineProps<{ dataset: string }>()
const { t } = useI18n()
const api = useApi()
const runs = useRuns()

const { value: all, unread } = useReading(
  () => props.dataset,
  async (signal) => {
    const id = props.dataset
    const [got, results] = await Promise.all([
      act(api, '/datasets/get', { id }, { signal }),
      act(api, '/pipeline/results', { dataset: id }, { signal }),
    ])
    return { info: got.info, runs: byRun(results) }
  },
  // Its own, and its results'.
  { bears: ({ dataset, source }) => dataset === props.dataset || source === props.dataset },
)

const active = useProperty('jobs', 'active')
watch(
  () => active.state.value?.value as Job[] | undefined,
  (now) => now && runs.follow(now),
  { immediate: true },
)

/** This dataset's runs of this session. */
const here = computed(() => runs.all.filter((run) => run.dataset.id === props.dataset))
/** Whether a run of this session found `ran`'s results there already. */
const reused = (ran: Ran) =>
  here.value.some((run) => {
    const batch = batchOf(run.job)
    return batch?.reused === true && batch.provenance.key === ran.key
  })

/** Each run's recipe as it is saved now, `null` when it isn't, read with the results. */
const saved = ref(new Map<string, Recipe | null>())
let asked = 0
watch(
  all,
  async (now) => {
    const mine = ++asked
    const names = [...new Set(now?.runs.map((ran) => ran.provenance.recipe.name))]
    const read = await Promise.all(
      names.map((name) =>
        act(api, '/pipeline/get_recipe', { name }).then(
          (recipe): Recipe | null => recipe,
          (error: unknown) => {
            if (error instanceof ApiError && error.reason === 'not_found') return null
            return undefined
          },
        ),
      ),
    )
    if (mine !== asked) return
    const kept = new Map<string, Recipe | null>()
    names.forEach((name, i) => read[i] !== undefined && kept.set(name, read[i]!))
    saved.value = kept
  },
  { immediate: true },
)
/** What has changed in `ran`'s recipe since it ran; `null` when it is no longer saved. */
function since(ran: Ran) {
  const now = saved.value.get(ran.provenance.recipe.name)
  return now === null ? null : now === undefined ? [] : changes(ran.provenance, now)
}
/** The runs whose values are open. */
const valuesOpen = reactive(new Set<string>())
/** A run's values are in each of its results: its first with frames. */
const valued = (ran: Ran) => ran.outputs.find(({ dataset }) => dataset.frames > 0)?.dataset

/** Why *Run again* was refused, by the run's key. */
const refused = reactive(new Map<string, string>())
async function again(ran: Ran): Promise<void> {
  const info = all.value?.info
  if (info === undefined) return
  refused.delete(ran.key)
  const why = await runs.start(
    ran.provenance.recipe.name,
    [{ id: info.id, name: info.name }],
    optionsOf(ran.provenance),
  )
  const text = why.get(info.id)
  if (text !== undefined) refused.set(ran.key, text)
}
</script>

<template>
  <section
    class="results"
    tabindex="-1"
    :aria-label="t('results.title', { dataset: all?.info.name ?? '' })"
  >
    <p v-if="unread !== undefined" class="refused" role="alert">
      {{ t('results.unread', { why: unread }) }}
    </p>
    <p v-else-if="all === undefined" role="status">{{ t('results.reading') }}</p>
    <template v-else>
      <header>
        <h1>{{ t('results.title', { dataset: all.info.name }) }}</h1>
        <a :href="`#/gallery/${all.info.id}`">{{ t('results.gallery') }}</a>
      </header>
      <p v-if="all.info.source" class="none">
        {{ t('results.isResult') }}
        <RouterLink :to="{ name: 'results', params: { dataset: all.info.source } }">
          {{ t('results.source') }}
        </RouterLink>
      </p>
      <p v-else-if="all.runs.length === 0" class="none">{{ t('results.none') }}</p>
      <RecipeRuns v-if="here.length > 0" :runs="here" :linked="false" />
      <article v-for="ran in all.runs" :key="ran.key" class="ran" :data-key="ran.key">
        <header>
          <h2>{{ ran.provenance.recipe.name }}</h2>
          <span class="about">{{ t('results.ran', { time: stamp(new Date(ran.created)) }) }}</span>
          <span v-if="reused(ran)" class="reused" data-reused>
            <Icon name="success" />{{ t('results.reused') }}
          </span>
        </header>
        <ul class="outputs">
          <li v-for="one in ran.outputs" :key="one.dataset.id" :data-output="one.output">
            <strong>{{ one.output }}</strong>
            <a :href="`#/gallery/${one.dataset.id}`">{{ one.dataset.name }}</a>
            <a v-if="one.dataset.frames > 0" :href="`#/gallery/${one.dataset.id}/view/1`">
              {{ t('results.view', { output: one.output }) }}
            </a>
          </li>
        </ul>
        <details>
          <summary>{{ t('results.provenance') }}</summary>
          <RunProvenance :provenance="ran.provenance" />
        </details>
        <details
          v-if="valued(ran)"
          data-values-of
          @toggle="
            ($event.target as HTMLDetailsElement).open
              ? valuesOpen.add(ran.key)
              : valuesOpen.delete(ran.key)
          "
        >
          <summary>{{ t('results.values.title') }}</summary>
          <ResultTable
            v-if="valuesOpen.has(ran.key)"
            :dataset="valued(ran)!.id"
            :frames="valued(ran)!.frames"
          />
        </details>
        <div class="again">
          <Button
            :label="t('results.again')"
            :aria-describedby="`again-${ran.key}`"
            :disabled="since(ran) === null"
            @click="again(ran)"
          />
          <div :id="`again-${ran.key}`" class="about">
            <p v-if="since(ran) === null">
              {{ t('results.gone', { recipe: ran.provenance.recipe.name }) }}
            </p>
            <p v-else-if="since(ran)!.length === 0">
              {{ t('results.againAbout', { recipe: ran.provenance.recipe.name }) }}
            </p>
            <template v-else>
              <p>{{ t('results.changed', { recipe: ran.provenance.recipe.name }) }}</p>
              <ul class="changes">
                <li
                  v-for="one in since(ran)!"
                  :key="one.path.join('.')"
                  :data-change="one.path.join('.')"
                >
                  <code>{{ one.path.join('.') }}</code>
                  {{ t('results.change', { was: one.a ?? '—', now: one.b ?? '—' }) }}
                </li>
              </ul>
            </template>
          </div>
          <p v-if="refused.has(ran.key)" class="refused" role="alert">{{ refused.get(ran.key) }}</p>
        </div>
      </article>
      <RunsCompared v-if="all.runs.length > 1" :runs="all.runs" />
    </template>
  </section>
</template>

<style scoped>
.results {
  display: grid;
  align-content: start;
  gap: var(--space-6);
  max-inline-size: 64rem;
  padding: var(--space-6);
}

header {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-1) var(--space-4);
}

h1,
h2,
p {
  margin: 0;
}

/* A run's heading, the page's second level, sized as a title. */
.ran h2 {
  font-size: var(--font-size-title);
}

h1 {
  flex: 1;
  overflow-wrap: anywhere;
}

.ran {
  display: grid;
  gap: var(--space-3);
  padding: var(--space-4);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

.about,
.none {
  color: var(--text-muted);
}

.reused {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  color: var(--success);
}

.outputs {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding: 0;
  list-style: none;
}

.outputs li {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-1) var(--space-3);
}

a {
  overflow-wrap: anywhere;
}

summary {
  cursor: pointer;
}

details[open] summary {
  margin-block-end: var(--space-2);
}

.again {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}

.again .about p {
  margin: 0;
}

.changes {
  margin: var(--space-1) 0 0;
  padding-inline-start: var(--space-4);
}

.refused {
  color: var(--danger);
  font-size: var(--font-size-small);
}
</style>
