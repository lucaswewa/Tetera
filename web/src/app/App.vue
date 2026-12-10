<script setup lang="ts">
// The app's frame: for now the page the route names, and the notices over every page. Its look
// is the tokens' (main.ts).
import { RouterView } from 'vue-router'
import NoticeRegion from '../ui/NoticeRegion.vue'
</script>

<template>
  <RouterView />
  <NoticeRegion />
</template>
