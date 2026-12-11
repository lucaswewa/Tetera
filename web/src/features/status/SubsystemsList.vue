<script setup lang="ts">
// The instrument in the status panel (P4.04b): each subsystem, with its level, as an icon and
// a word, and its reasons, as the server last said them, and when.
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'
import { clockTime } from '../../ui/time'
import { LOOKS } from './levels'
import { useStatus } from './status'

const { t } = useI18n()
const store = useStatus()
</script>

<template>
  <section class="subsystems">
    <h3>{{ t('status.instrument') }}</h3>
    <p v-if="store.status === undefined" class="unknown">{{ t('status.unknown') }}</p>
    <template v-else>
      <ul>
        <li
          v-for="one in store.status.subsystems"
          :key="one.name"
          :data-subsystem="one.name"
          :data-level="one.level"
        >
          <p class="name">
            <span class="icon" :style="{ color: LOOKS[one.level].colour }">
              <Icon :name="LOOKS[one.level].icon" />
            </span>
            <strong>{{ one.name }}</strong>
            <span class="level">{{ t(`status.levels.${one.level}`) }}</span>
          </p>
          <ul class="reasons">
            <li v-for="reason in one.reasons" :key="reason">{{ reason }}</li>
          </ul>
        </li>
      </ul>
      <p class="read">{{ t('status.read', { time: clockTime(store.status.at) }) }}</p>
    </template>
  </section>
</template>

<style scoped>
.subsystems,
.subsystems > ul {
  display: grid;
  gap: var(--space-3);
}

ul {
  margin: 0;
  padding: 0;
  list-style: none;
}

.name {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.icon {
  display: flex;
}

.level,
.read,
.unknown {
  color: var(--text-muted);
}

.reasons {
  padding-inline-start: calc(var(--icon) + var(--space-2));
  overflow-wrap: anywhere;
  color: var(--text-muted);
  font-size: var(--font-size-small);
}
</style>
