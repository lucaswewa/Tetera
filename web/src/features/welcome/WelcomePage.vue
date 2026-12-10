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
  max-width: 40rem;
  margin: 4rem auto;
  padding: 0 1.5rem;
}
</style>
