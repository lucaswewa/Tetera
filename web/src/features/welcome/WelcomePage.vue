<script setup lang="ts">
// The first page: the app's name, and that it is being built.
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
</script>

<template>
  <main class="welcome">
    <h1>{{ t('app.name') }}</h1>
    <p>{{ t('welcome.building') }}</p>
  </main>
</template>

<style scoped>
.welcome {
  display: grid;
  gap: var(--space-3);
  max-width: 40rem;
  margin: var(--space-12) auto;
  padding: 0 var(--space-6);
}

.welcome p {
  color: var(--text-muted);
}
</style>
