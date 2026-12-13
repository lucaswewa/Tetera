<script setup lang="ts">
// A scale bar over a picture's bottom-left corner (P4.06c′): `length` µm, `width` CSS pixels long,
// its length over it as `text`, and as a whole named `label`.
defineProps<{ length: number; width: number; text: string; label: string }>()
</script>

<template>
  <div class="scale" role="img" :aria-label="label" :data-length="length">
    <span class="text" aria-hidden="true">{{ text }}</span>
    <span class="bar" :style="{ inlineSize: `${width}px` }" />
  </div>
</template>

<style scoped>
.scale {
  position: absolute;
  inset-block-end: var(--space-3);
  inset-inline-start: var(--space-3);
  display: grid;
  justify-items: start;
  gap: var(--space-1);
  pointer-events: none;
}
.text {
  padding: 0 var(--space-1);
  border-radius: var(--radius-raised);
  background: var(--surface-raised);
  color: var(--text);
  font-size: var(--font-size-small);
  font-variant-numeric: tabular-nums;
}
/* The overlays' line and halo, as the crosshair's, whatever the theme: seen on a bright field
 * and a dark one. */
.bar {
  block-size: 4px;
  min-inline-size: 1px;
  background: var(--overlay-line);
  box-shadow: 0 0 0 1.5px var(--overlay-halo);
}
</style>
