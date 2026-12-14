<script setup lang="ts">
// The Settings tab with the look's chooser in its Display section (P4.11a′), calibration's wizard
// in its Calibration section (P4.11b), the extensions' in their Extensions section (P4.11b″), and
// the simulator's in its Simulator section (P4.11b′): made here, in `app/`, as the page joins
// features (ADR-0035).
import CalibrationWizard from '../features/calibration/CalibrationWizard.vue'
import ExtensionsSection from '../features/extensions/ExtensionsSection.vue'
import SettingsTab from '../features/settings/SettingsTab.vue'
import SimulatorSection from '../features/simulator/SimulatorSection.vue'
import LookChooser from '../features/theme/LookChooser.vue'
</script>

<template>
  <SettingsTab>
    <template #display>
      <LookChooser />
    </template>
    <template #calibration>
      <CalibrationWizard />
    </template>
    <template #extensions>
      <ExtensionsSection />
    </template>
    <template #simulator>
      <SimulatorSection />
    </template>
  </SettingsTab>
</template>
