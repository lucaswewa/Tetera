<script setup lang="ts">
// The app: the page the route names, the shell with its tabs or a developer's page, and the
// notices over every page. Its look is the tokens' (main.ts).
import { RouterView } from 'vue-router'
import NoticeRegion from '../ui/NoticeRegion.vue'
</script>

<template>
  <RouterView />
  <NoticeRegion />
</template>
