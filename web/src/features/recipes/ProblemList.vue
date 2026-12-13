<script setup lang="ts">
// A part's problems, in the words of the server's check (P4.09a‴), each marked.
import Icon from '../../ui/Icon.vue'

defineProps<{ problems: readonly string[] }>()
</script>

<template>
  <ul v-if="problems.length > 0" class="problems">
    <li v-for="(problem, at) in problems" :key="at"><Icon name="warning" />{{ problem }}</li>
  </ul>
</template>

<style scoped>
.problems {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding: 0;
  list-style: none;
  color: var(--warning);
  font-size: var(--font-size-small);
}

li {
  display: flex;
  gap: var(--space-1);
  align-items: baseline;
  overflow-wrap: anywhere;
}
</style>
