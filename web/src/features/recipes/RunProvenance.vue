<script setup lang="ts">
// Where a run's results came from (P4.09b): the recipe as it ran, each step with the version that
// ran and its parameters as they were; what each of its inputs was given, and the calibration;
// Tetera's version, the backend, the tiles and the key its results are known by.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Provenance, RanOn } from './runs'

const props = defineProps<{ provenance: Provenance }>()
const counted = new Intl.NumberFormat('en')
const { t } = useI18n()

const on = computed(() => (props.provenance.inputs ?? {}) as RanOn)
const steps = computed(() =>
  props.provenance.recipe.nodes.map(({ id, node, params }) => ({
    id,
    node,
    version: props.provenance.nodes.find((one) => one.id === id)?.version ?? '?',
    params: JSON.stringify(params ?? {}),
  })),
)
const facts = computed<[string, string][]>(() => {
  const { recipe, tetera, backend, tiles } = props.provenance
  const set = on.value.calibration
  const given = Object.entries(on.value.given ?? {}).map(([input, what]) =>
    t('results.given', { input, what: t(`results.gives.${what.replace('calibration.', '')}`) }),
  )
  return [
    ['recipe', recipe.name],
    [
      'frames',
      tiles
        ? t('results.tiles', { w: counted.format(tiles[0]!), h: counted.format(tiles[1]!) })
        : t('results.whole'),
    ],
    ['given', given.join('; ')],
    [
      'calibration',
      set
        ? t('results.calibration', { objective: set.objective ?? '?', version: set.version ?? '?' })
        : t('results.noCalibration'),
    ],
    ['tetera', tetera],
    ['backend', backend],
  ]
})
</script>

<template>
  <div class="provenance" data-provenance>
    <dl class="facts">
      <template v-for="[name, value] in facts" :key="name">
        <dt>{{ t(`results.facts.${name}`) }}</dt>
        <dd :data-fact="name">{{ value }}</dd>
      </template>
      <dt>{{ t('results.facts.key') }}</dt>
      <dd data-fact="key">
        <code>{{ provenance.key }}</code>
      </dd>
    </dl>
    <h3>{{ t('results.steps') }}</h3>
    <ol>
      <li v-for="step in steps" :key="step.id" :data-step="step.id">
        <strong>{{ step.id }}</strong>
        <span class="about">{{
          t('results.node', { node: step.node, version: step.version })
        }}</span>
        <code>{{ step.params }}</code>
      </li>
    </ol>
  </div>
</template>

<style scoped>
.provenance {
  display: grid;
  gap: var(--space-2);
}

.facts {
  display: grid;
  grid-template-columns: minmax(8rem, max-content) minmax(0, 1fr);
  gap: var(--space-1) var(--space-4);
  margin: 0;
}

dt,
.about {
  color: var(--text-muted);
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
}

h3 {
  margin: 0;
  font-size: var(--font-size-body);
}

ol {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding-inline-start: var(--space-6);
}

li {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-1) var(--space-2);
}

code {
  font-size: var(--font-size-small);
  overflow-wrap: anywhere;
}
</style>
