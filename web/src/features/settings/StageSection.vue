<script setup lang="ts">
// The Stage section (P4.11a′): the speed of a move that names none, as the Control tab's pane
// sets it, written as it is committed, and its reset, back to the server's own. What is shown is
// the server's, here or elsewhere set. A job's moves name their own speeds, so a change while one
// runs is taken for the moves after; a refusal shows at the field, in the server's words.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import { useProperty } from '../../api/live'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import { said, SPEEDS } from './settings'

const { t } = useI18n()
const api = useApi()
const property = useProperty('stage', 'speed')
const speed = computed(() => property.state.value?.value as number | undefined)
/** Why the server refused the last write, or the reset, whichever came last. */
const refused = ref<string>()
const busy = ref(false)

async function write(value: number): Promise<void> {
  await property.write(value)
  refused.value = property.state.value?.refusal
}

/** The speed back to the server's own; the property tells the new value. */
async function reset(): Promise<void> {
  busy.value = true
  refused.value = undefined
  try {
    await api.call((signal) => api.fetcher.POST('/stage/speed/reset', { signal }))
  } catch (error) {
    refused.value = said(error)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="stage" aria-labelledby="settings-stage" data-section="stage">
    <h2 id="settings-stage">{{ t('settings.section.stage') }}</h2>
    <p class="about">{{ t('settings.stage.about') }}</p>
    <p v-if="property.state.value?.unread" class="unread" role="alert">
      {{ t('settings.stage.unread', { why: property.state.value.unread }) }}
    </p>
    <div v-else-if="speed !== undefined" class="setting" data-field="speed">
      <Field
        :label="t('settings.stage.speed')"
        :hint="t('settings.stage.speedHint', { min: SPEEDS.min, max: SPEEDS.max })"
        :error="refused"
      >
        <NumberField
          :model-value="speed"
          :min="SPEEDS.min"
          :max="SPEEDS.max"
          :step="100"
          @update:model-value="write"
        />
      </Field>
      <div>
        <Button :label="t('settings.reset')" icon="reset" :disabled="busy" @click="reset" />
      </div>
    </div>
    <p v-else class="waiting" role="status">{{ t('settings.stage.reading') }}</p>
  </section>
</template>

<style scoped>
.stage {
  display: grid;
  gap: var(--space-4);
  max-inline-size: 48rem;
}

h2 {
  font-size: var(--font-size-title);
}

.about,
.waiting {
  margin: 0;
  color: var(--text-muted);
}

.setting {
  display: grid;
  gap: var(--space-2);
  max-inline-size: 24rem;
}

.unread {
  margin: 0;
  color: var(--danger);
}
</style>
