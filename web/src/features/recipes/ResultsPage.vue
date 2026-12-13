<script setup lang="ts">
// A dataset's results (P4.09b), at `#/results/<dataset>`, the Workspace's: by the run that made
// them, the newest first, read again as they change. Each run with its outputs, each opened in the
// viewer or in the Gallery, where it came from, and *Run again*: the recipe by its name, as it is
// saved now, which it says, on the same dataset, in the same tiles or whole frames. A run of this session that found its results
// there already says so.
import { computed, reactive, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import { useReading } from '../../api/reading'
import Button from '../../ui/Button.vue'
import Icon from '../../ui/Icon.vue'
import { stamp } from '../../ui/time'
import RecipeRuns from './RecipeRuns.vue'
import RunProvenance from './RunProvenance.vue'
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
          <h3>{{ ran.provenance.recipe.name }}</h3>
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
        <div class="again">
          <Button
            :label="t('results.again')"
            :aria-describedby="`again-${ran.key}`"
            @click="again(ran)"
          />
          <p :id="`again-${ran.key}`" class="about">
            {{ t('results.againAbout', { recipe: ran.provenance.recipe.name }) }}
          </p>
          <p v-if="refused.has(ran.key)" class="refused" role="alert">{{ refused.get(ran.key) }}</p>
        </div>
      </article>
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
h3,
p {
  margin: 0;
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

.refused {
  color: var(--danger);
  font-size: var(--font-size-small);
}
</style>
