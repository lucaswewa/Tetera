<script setup lang="ts">
// The gallery's controls (ADR-0038): each control in each state, in a field and without one,
// its value shown beside it, for the eye, the keyboard and axe; and each button's kind, enabled
// and disabled, the last pressed shown.
import { reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import Button, { type ButtonKind } from '../../ui/Button.vue'
import Checkbox from '../../ui/Checkbox.vue'
import Field from '../../ui/Field.vue'
import IconButton from '../../ui/IconButton.vue'
import NumberField from '../../ui/NumberField.vue'
import Switch from '../../ui/Switch.vue'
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
/** Checkboxes and switches, each by its kind: the two that toggle, in each state. */
const TOGGLES = { checkbox: Checkbox, switch: Switch } as const
const toggles = reactive<Record<keyof typeof TOGGLES, Record<State, boolean>>>({
  checkbox: { enabled: false, disabled: true, readonly: true, invalid: true },
  switch: { enabled: false, disabled: true, readonly: true, invalid: true },
})
const alone = reactive({ search: '', zoom: 1, checkbox: true, switch: true })
const KINDS: ButtonKind[] = ['primary', 'outlined', 'danger', 'bare']
const pressed = ref('')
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

    <section v-for="(toggle, kind) in TOGGLES" :key="kind">
      <h2>{{ t(`controlsPage.${kind}`) }}</h2>
      <div class="states">
        <div v-for="state in STATES" :key="state" class="state" :data-control="`${kind}-${state}`">
          <Field
            :label="t(`controlsPage.states.${state}`)"
            :hint="t(`controlsPage.${kind}Hint`)"
            :error="state === 'invalid' ? t(`controlsPage.${kind}Error`) : undefined"
          >
            <component
              :is="toggle"
              v-model="toggles[kind][state]"
              :disabled="state === 'disabled'"
              :readonly="state === 'readonly'"
            />
          </Field>
          <output class="value">{{ shown(toggles[kind][state]) }}</output>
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
        <div class="state" data-control="checkbox-alone">
          <Checkbox v-model="alone.checkbox" :label="t('controlsPage.autofocus')" />
          <output class="value">{{ shown(alone.checkbox) }}</output>
        </div>
        <div class="state" data-control="switch-alone">
          <Switch v-model="alone.switch" :label="t('controlsPage.live')" />
          <output class="value">{{ shown(alone.switch) }}</output>
        </div>
      </div>
    </section>

    <section>
      <h2>{{ t('controlsPage.buttons') }}</h2>
      <div v-for="disabled in [false, true]" :key="String(disabled)" class="buttons">
        <Button
          v-for="kind in KINDS"
          :key="kind"
          :data-control="`button-${kind}${disabled ? '-disabled' : ''}`"
          :kind="kind"
          :label="t(`controlsPage.kinds.${kind}`)"
          :icon="kind === 'primary' ? 'check' : undefined"
          :disabled="disabled"
          @click="pressed = kind"
        />
        <IconButton
          :data-control="`icon-button${disabled ? '-disabled' : ''}`"
          icon="close"
          :label="t('controlsPage.close')"
          :disabled="disabled"
          @click="pressed = 'close'"
        />
      </div>
      <output class="value" data-control="pressed">{{ shown(pressed) }}</output>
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

.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
}

.value {
  font-size: var(--font-size-small);
}
</style>
