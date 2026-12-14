<script setup lang="ts">
// A depth map as a surface (P4.10c″), drawn on the theme's background, which it follows: made
// here, in `app/`, as the page joins features.
import { useLook } from '../features/theme/look'
import SurfacePage from '../features/volume/SurfacePage.vue'

defineProps<{ dataset: string; what: string }>()
const look = useLook()
</script>

<template>
  <SurfacePage :dataset :what :scheme="look.scheme" />
</template>
