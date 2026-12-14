<script setup lang="ts">
// The buttons a view in 3D is turned, zoomed and shown whole again by, as its keys are (P4.10c,
// P4.10c″): the volume's and the surface's alike.
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import type { Steered } from './keys'

/** `reset`: what showing it whole again is called. */
defineProps<{ view: Steered; reset: string; keys: string }>()
const { t } = useI18n()
</script>

<template>
  <div class="turns" role="group" :aria-label="t('volume.turn')">
    <Button :label="t('volume.left')" @click="view.turn(-10, 0)" />
    <Button :label="t('volume.right')" @click="view.turn(10, 0)" />
    <Button :label="t('volume.up')" @click="view.turn(0, 10)" />
    <Button :label="t('volume.down')" @click="view.turn(0, -10)" />
  </div>
  <div class="turns">
    <Button :label="t('volume.nearer')" @click="view.zoom(1.25)" />
    <Button :label="t('volume.farther')" @click="view.zoom(0.8)" />
    <Button :label="reset" @click="view.reset()" />
  </div>
  <p class="about">{{ keys }}</p>
</template>

<style scoped>
.turns {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.about {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}
</style>
