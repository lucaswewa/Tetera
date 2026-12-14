<script setup lang="ts">
// The Settings tab with the look's chooser in its Display section (P4.11a′): made here, in
// `app/`, as the page joins features (ADR-0035).
import SettingsTab from '../features/settings/SettingsTab.vue'
import LookChooser from '../features/theme/LookChooser.vue'
</script>

<template>
  <SettingsTab>
    <template #display>
      <LookChooser />
    </template>
  </SettingsTab>
</template>
