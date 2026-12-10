<script setup lang="ts">
// The gallery's choosers (ADR-0038): the select and the toggle group in each state, in a field
// and without one, their values shown beside them; and tooltips, the last at the page's foot,
// so that Tab scrolls to it.
import { computed, reactive } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import IconButton from '../../ui/IconButton.vue'
import Select from '../../ui/Select.vue'
import ToggleGroup from '../../ui/ToggleGroup.vue'
import Tooltip from '../../ui/Tooltip.vue'

const { t } = useI18n()
const STATES = ['enabled', 'disabled', 'readonly', 'invalid'] as const
type State = (typeof STATES)[number]

const objectives = computed(() => [
  ...(['o4', 'o10', 'o20', 'o40'] as const).map((o) => ({
    value: o,
    label: t(`choosersPage.objectives.${o}`),
  })),
  { value: 'o60', label: t('choosersPage.objectives.o60'), disabled: true },
])
const binnings = computed(() =>
  (['b1', 'b2', 'b4'] as const).map((b) => ({ value: b, label: t(`choosersPage.binnings.${b}`) })),
)
const chosen = reactive({
  select: { enabled: 'o10', disabled: 'o10', readonly: 'o10', invalid: 'o40' } as Record<
    State,
    string
  >,
  toggle: { enabled: 'b1', disabled: 'b1', readonly: 'b2', invalid: 'b4' } as Record<State, string>,
  alone: { select: '', toggle: 'b2' },
})
const shown = (value: unknown) => t('choosersPage.value', { value: JSON.stringify(value) })
</script>

<template>
  <main class="choosers">
    <h1>{{ t('choosersPage.title') }}</h1>
    <p class="intro">{{ t('choosersPage.intro') }}</p>
    <p>
      <a href="#/dev/gallery">{{ t('choosersPage.back') }}</a>
    </p>

    <section>
      <h2>{{ t('choosersPage.select') }}</h2>
      <div class="states">
        <div v-for="state in STATES" :key="state" class="state" :data-control="`select-${state}`">
          <Field
            :label="t(`choosersPage.states.${state}`)"
            :hint="t('choosersPage.objectiveHint')"
            :error="state === 'invalid' ? t('choosersPage.objectiveError') : undefined"
          >
            <Select
              v-model="chosen.select[state]"
              :options="objectives"
              :disabled="state === 'disabled'"
              :readonly="state === 'readonly'"
            />
          </Field>
          <output class="value">{{ shown(chosen.select[state]) }}</output>
        </div>
      </div>
    </section>

    <section>
      <h2>{{ t('choosersPage.toggle') }}</h2>
      <div class="states">
        <div v-for="state in STATES" :key="state" class="state" :data-control="`toggle-${state}`">
          <Field
            :label="t(`choosersPage.states.${state}`)"
            :hint="t('choosersPage.binningHint')"
            :error="state === 'invalid' ? t('choosersPage.binningError') : undefined"
          >
            <ToggleGroup
              v-model="chosen.toggle[state]"
              :options="binnings"
              :disabled="state === 'disabled'"
              :readonly="state === 'readonly'"
            />
          </Field>
          <output class="value">{{ shown(chosen.toggle[state]) }}</output>
        </div>
      </div>
    </section>

    <section>
      <h2>{{ t('choosersPage.alone') }}</h2>
      <div class="states">
        <div class="state" data-control="select-alone">
          <Select
            v-model="chosen.alone.select"
            :options="objectives"
            :label="t('choosersPage.objective')"
            :placeholder="t('choosersPage.choose')"
          />
          <output class="value">{{ shown(chosen.alone.select) }}</output>
        </div>
        <div class="state" data-control="toggle-alone">
          <ToggleGroup
            v-model="chosen.alone.toggle"
            :options="binnings"
            :label="t('choosersPage.binning')"
          />
          <output class="value">{{ shown(chosen.alone.toggle) }}</output>
        </div>
      </div>
    </section>

    <section class="tooltips">
      <h2>{{ t('choosersPage.tooltips') }}</h2>
      <div class="row">
        <Tooltip :text="t('choosersPage.captureTip')">
          <Button data-control="tooltip-button" kind="primary" :label="t('choosersPage.capture')" />
        </Tooltip>
        <IconButton data-control="tooltip-icon" icon="accent" :label="t('choosersPage.settings')" />
        <IconButton data-control="tooltip-close" icon="close" :label="t('choosersPage.close')" />
      </div>
    </section>
  </main>
</template>

<style scoped>
.choosers {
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

.row {
  display: flex;
  gap: var(--space-3);
  align-items: center;
}
</style>
