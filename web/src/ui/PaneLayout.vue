<script setup lang="ts">
// A tab with a control pane (P4.04a): the pane, 400 px wide, then the view, which takes the rest
// of the tab. A tab without a pane doesn't use it. A pane whose every control waits takes the focus
// itself, under the name given (P4.07b), so the arrow keys still scroll it (WCAG 2.1.1).
defineProps<{ held?: string | undefined }>()
</script>

<template>
  <div class="pane-layout">
    <section class="pane" :tabindex="held && 0" :aria-label="held">
      <slot name="pane" />
    </section>
    <section class="view">
      <slot />
    </section>
  </div>
</template>

<style scoped>
.pane-layout {
  display: grid;
  grid-template-columns: 400px minmax(0, 1fr);
  block-size: 100%;
}

.pane {
  display: grid;
  align-content: start;
  gap: var(--space-4);
  overflow: auto;
  padding: var(--space-6);
  border-inline-end: var(--hairline) solid var(--line-hairline);
  background: var(--surface-pane);
}

.view {
  overflow: auto;
  padding: var(--space-6);
}
</style>
