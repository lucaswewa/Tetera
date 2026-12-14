<script setup lang="ts">
// A volume in 3D (P4.10c), drawn on the theme's background, which it follows: made here, in
// `app/`, as the page joins features.
import { useLook } from '../features/theme/look'
import VolumePage from '../features/volume/VolumePage.vue'

defineProps<{ dataset: string; what: string }>()
const look = useLook()
</script>

<template>
  <VolumePage :dataset :what :scheme="look.scheme" />
</template>
