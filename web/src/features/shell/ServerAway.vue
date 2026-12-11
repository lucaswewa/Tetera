<script setup lang="ts">
// The page in the tab's place while the server is away (P4.04a): the tab is kept behind it,
// hidden, and is back as it was once the server answers.
import { useI18n } from 'vue-i18n'
import Icon from '../../ui/Icon.vue'

defineProps<{ lost: boolean }>()

const { t } = useI18n()
</script>

<template>
  <section class="server-away">
    <Icon name="no-server" large />
    <h1>{{ t('shell.away.title') }}</h1>
    <p>{{ lost ? t('shell.away.lost') : t('shell.away.waiting') }}</p>
    <p class="trying">{{ t('shell.away.trying') }}</p>
  </section>
</template>

<style scoped>
.server-away {
  display: grid;
  justify-items: start;
  align-content: start;
  gap: var(--space-3);
  max-inline-size: 40rem;
  padding: var(--space-12) var(--space-6);
}

.trying {
  color: var(--text-muted);
}
</style>
