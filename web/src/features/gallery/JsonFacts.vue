<script setup lang="ts">
// A JSON value as named facts (P4.08a″), a group within a group set in under its name: what the
// server keeps without saying its shape, as the instrument as it was, or a node's parameters.
import { computed } from 'vue'
import { shown, type Shown } from './details'

const props = defineProps<{ value: unknown; depth?: number }>()
const all = computed<[string, Shown][]>(() => {
  const read = props.depth === undefined ? shown(props.value) : (props.value as Shown)
  return 'group' in read ? read.group : [['', read]]
})
</script>

<template>
  <dl class="facts">
    <template v-for="[name, part] in all" :key="name">
      <template v-if="'group' in part">
        <dt class="over">{{ name }}</dt>
        <dd class="over"><JsonFacts :value="part" :depth="(depth ?? 0) + 1" /></dd>
      </template>
      <template v-else>
        <dt>{{ name }}</dt>
        <dd>{{ part.text }}</dd>
      </template>
    </template>
  </dl>
</template>

<style scoped src="./facts.css"></style>
<style scoped>
.over {
  grid-column: 1 / -1;
}

dd.over {
  padding-inline-start: var(--space-4);
}
</style>
