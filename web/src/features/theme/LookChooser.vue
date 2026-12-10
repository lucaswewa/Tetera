<script setup lang="ts">
// The theme and the accent, chosen. Plain lists for now: P4.02c's choosers replace them.
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import { ACCENTS, THEMES } from '../../ui/theme'
import { useLook } from './look'

const look = useLook()
const { t } = useI18n()

function chooseTheme(event: Event): void {
  const theme = THEMES.find((name) => name === (event.target as HTMLSelectElement).value)
  if (theme !== undefined) look.choose({ theme })
}

function chooseAccent(event: Event): void {
  const accent = ACCENTS.find((name) => name === (event.target as HTMLSelectElement).value)
  if (accent !== undefined) look.choose({ accent })
}
</script>

<template>
  <div class="chooser">
    <label class="field">
      <span class="label">
        <Icon :name="look.scheme === 'dark' ? 'theme-dark' : 'theme-light'" />
        {{ t('look.theme') }}
      </span>
      <select :value="look.theme" @change="chooseTheme">
        <option v-for="theme in THEMES" :key="theme" :value="theme">
          {{ t(`look.themes.${theme}`) }}
        </option>
      </select>
    </label>
    <label class="field">
      <span class="label">
        <Icon name="accent" />
        {{ t('look.accent') }}
      </span>
      <select :value="look.accent" @change="chooseAccent">
        <option v-for="accent in ACCENTS" :key="accent" :value="accent">
          {{ t(`look.accents.${accent}`) }}
        </option>
      </select>
    </label>
    <p class="in-use">{{ t('look.inUse', { scheme: t(`look.schemes.${look.scheme}`) }) }}</p>
  </div>
</template>

<style scoped>
.chooser {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--space-4);
}

.field {
  display: grid;
  gap: var(--space-1);
  min-width: 14rem;
}

.label {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-weight: var(--weight-semibold);
}

select {
  height: var(--control);
  padding: 0 var(--space-2);
  border: var(--hairline) solid var(--line-field);
  border-radius: 0;
  background: var(--surface-field);
}

.in-use {
  color: var(--text-muted);
  line-height: var(--control);
}
</style>
