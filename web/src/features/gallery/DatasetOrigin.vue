<script setup lang="ts">
// Where a result came from (P4.08a″): the dataset it was made of, the recipe as it ran, each node
// with its version and its parameters, its inputs, and the key its provenance is known by.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Details, Provenance } from './details'
import JsonFacts from './JsonFacts.vue'

const props = defineProps<{ derived: NonNullable<Details['metadata']['derived']> }>()
const { t } = useI18n()
const ran = computed(() => props.derived.provenance as Provenance)
/** Each node as it ran: its version that ran, where the recipe may leave it open. */
const nodes = computed(() =>
  ran.value.recipe.nodes.map(({ id, node, params }) => ({
    id,
    node,
    params,
    version: ran.value.nodes.find((one) => one.id === id)?.version,
  })),
)
const some = (value: unknown) =>
  typeof value === 'object' && value !== null && Object.keys(value).length > 0
</script>

<template>
  <section class="part" data-origin>
    <h3>{{ t('dataset.origin') }}</h3>
    <p>
      {{ t('dataset.from', { output: derived.output, recipe: ran.recipe.name }) }}
      <a :href="`#/gallery/${derived.source}`">{{ t('dataset.source') }}</a>
    </p>
    <ol>
      <li v-for="one in nodes" :key="one.id">
        <strong>{{ one.id }}</strong>
        <span class="about">{{
          t('dataset.node', { node: one.node, version: one.version ?? '?' })
        }}</span>
        <JsonFacts v-if="some(one.params)" :value="one.params" />
      </li>
    </ol>
    <template v-if="some(ran.inputs)">
      <h4>{{ t('dataset.inputs') }}</h4>
      <JsonFacts :value="ran.inputs" />
    </template>
    <p class="about">
      {{ t('dataset.ran', { tetera: ran.tetera, backend: ran.backend }) }}
      <code>{{ derived.key }}</code>
    </p>
  </section>
</template>

<style scoped src="./parts.css"></style>
<style scoped>
ol {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding-inline-start: var(--space-6);
}

p.about {
  margin: 0;
  overflow-wrap: anywhere;
}
</style>
