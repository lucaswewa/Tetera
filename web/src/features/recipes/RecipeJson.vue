<script setup lang="ts">
// The open recipe as JSON (P4.09a″), read only: what the editor's list makes of it, as it would
// be saved, its steps in running order.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Recipe } from './recipe'

const props = defineProps<{ recipe: Recipe }>()
const { t } = useI18n()

const text = computed(() => JSON.stringify(props.recipe, null, 2))
</script>

<template>
  <details class="recipe-json">
    <summary>{{ t('recipes.json') }}</summary>
    <pre tabindex="0" :aria-label="t('recipes.json')"><code>{{ text }}</code></pre>
  </details>
</template>

<style scoped>
summary {
  font-weight: var(--weight-semibold);
  cursor: pointer;
}

pre {
  overflow: auto;
  max-block-size: 32rem;
  margin: var(--space-2) 0 0;
  padding: var(--space-3);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-control);
  background: var(--surface-raised);
  font-size: var(--font-size-small);
}
</style>
