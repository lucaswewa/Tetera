<script setup lang="ts">
// The gallery's controls (ADR-0038): each control in each state, in a field and without one,
// its value shown beside it, for the eye, the keyboard and axe.
import { reactive } from 'vue'
import { useI18n } from 'vue-i18n'
import Field from '../../ui/Field.vue'
import NumberField from '../../ui/NumberField.vue'
import TextField from '../../ui/TextField.vue'

const { t } = useI18n()
const STATES = ['enabled', 'disabled', 'readonly', 'invalid'] as const
type State = (typeof STATES)[number]

const texts = reactive<Record<State, string>>({
  enabled: '',
  disabled: 'Slide 12',
  readonly: 'Slide 12',
  invalid: 'Slide 12?',
})
const numbers = reactive<Record<State, number>>({
  enabled: 10,
  disabled: 10,
  readonly: 10,
  invalid: 120,
})
const alone = reactive({ search: '', zoom: 1 })
const shown = (value: unknown) => t('controlsPage.value', { value: JSON.stringify(value) })
</script>

<template>
  <main class="controls">
    <h1>{{ t('controlsPage.title') }}</h1>
    <p class="intro">{{ t('controlsPage.intro') }}</p>
    <p>
      <a href="#/dev/gallery">{{ t('controlsPage.back') }}</a>
    </p>

    <section>
      <h2>{{ t('controlsPage.text') }}</h2>
      <div class="states">
        <div v-for="state in STATES" :key="state" class="state" :data-control="`text-${state}`">
          <Field
            :label="t(`controlsPage.states.${state}`)"
            :hint="t('controlsPage.textHint')"
            :error="state === 'invalid' ? t('controlsPage.textError') : undefined"
          >
            <TextField
              v-model="texts[state]"
              :disabled="state === 'disabled'"
              :readonly="state === 'readonly'"
            />
          </Field>
          <output class="value">{{ shown(texts[state]) }}</output>
        </div>
      </div>
    </section>

    <section>
      <h2>{{ t('controlsPage.number') }}</h2>
      <div class="states">
        <div v-for="state in STATES" :key="state" class="state" :data-control="`number-${state}`">
          <Field
            :label="t(`controlsPage.states.${state}`)"
            :hint="t('controlsPage.numberHint')"
            :error="state === 'invalid' ? t('controlsPage.numberError') : undefined"
          >
            <NumberField
              v-model="numbers[state]"
              :min="0"
              :max="100"
              :step="0.5"
              :disabled="state === 'disabled'"
              :readonly="state === 'readonly'"
            />
          </Field>
          <output class="value">{{ shown(numbers[state]) }}</output>
        </div>
      </div>
    </section>

    <section>
      <h2>{{ t('controlsPage.alone') }}</h2>
      <div class="states">
        <div class="state" data-control="text-alone">
          <TextField v-model="alone.search" :label="t('controlsPage.search')" />
          <output class="value">{{ shown(alone.search) }}</output>
        </div>
        <div class="state" data-control="number-alone">
          <NumberField
            v-model="alone.zoom"
            :label="t('controlsPage.zoom')"
            :min="0.25"
            :step="0.25"
          />
          <output class="value">{{ shown(alone.zoom) }}</output>
        </div>
      </div>
    </section>
  </main>
</template>

<style scoped>
.controls {
  display: grid;
  gap: var(--space-6);
  max-width: 72rem;
  margin: 0 auto;
  padding: var(--space-6);
}

section {
  display: grid;
  gap: var(--space-3);
}

.intro,
.value {
  color: var(--text-muted);
}

.states {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(14rem, 1fr));
  gap: var(--space-4);
  align-items: start;
}

.state {
  display: grid;
  gap: var(--space-2);
}

.value {
  font-size: var(--font-size-small);
}
</style>
