<script setup lang="ts">
// A dataset's thumbnail in its place (P4.08a′), which is held before it comes; one that can't be
// had is the Gallery's icon. It says nothing: the dataset's name is beside it.
import { ref } from 'vue'
import { thumbnailPath } from '../../api/media'
import Icon from '../../ui/Icon.vue'

defineProps<{ dataset: string }>()
const failed = ref(false)
</script>

<template>
  <span class="thumbnail">
    <Icon v-if="failed" name="gallery" />
    <img v-else :src="thumbnailPath(dataset)" alt="" loading="lazy" @error="failed = true" />
  </span>
</template>

<style scoped>
.thumbnail {
  display: grid;
  place-items: center;
  aspect-ratio: 3 / 2;
  overflow: hidden;
  border-radius: var(--radius-control);
  background: var(--surface-open);
  color: var(--text-muted);
}

img {
  inline-size: 100%;
  block-size: 100%;
  min-block-size: 0;
  object-fit: contain;
}
</style>
