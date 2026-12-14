<script setup lang="ts">
// The Workspace tab (P4.09a′): the recipes' library in its pane, and beside it the open recipe in
// the editor, at its own address, `#/workspace/<name>`, or one begun from nothing at
// `#/workspace`. The open recipe is kept as the tab is left: coming back to `#/workspace` comes
// back to it. A feature's page for now; the Workspace's later parts are joined to it in `app/`.
// Opening another recipe, or *New recipe*, while the open one has changes asks first (P4.09a‴);
// one saved under another name goes to that name's address. A saved recipe is run on datasets from
// its row in the library or from the editor, and the runs made are followed in the pane (P4.09b).
// The reports' templates are a link away (P4.10d‴).
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteUpdate, useRoute, useRouter, type RouteLocationRaw } from 'vue-router'
import AlertDialog from '../../ui/AlertDialog.vue'
import { useProperty } from '../../api/live'
import PaneLayout from '../../ui/PaneLayout.vue'
import { useEditor } from './editor'
import { useLibrary } from './library'
import RecipeEditor from './RecipeEditor.vue'
import RecipeLibrary from './RecipeLibrary.vue'
import RecipeRuns from './RecipeRuns.vue'
import RunDialog from './RunDialog.vue'
import { useRuns, type Job } from './runs'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const editor = useEditor()
const recipes = useLibrary()
const runs = useRuns()
const active = useProperty('jobs', 'active')
watch(
  () => active.state.value?.value as Job[] | undefined,
  (now) => now && runs.follow(now),
  { immediate: true },
)
/** The recipe *Run on…* is for, and whether its dialog is open. */
const running = ref<string>()
const runOpen = ref(false)
function run(recipe: string): void {
  running.value = recipe
  runOpen.value = true
}

/** The recipe whose address this is, if it is one's. */
const asked = computed(() => String(route.params.recipe ?? '') || undefined)

watch(
  asked,
  (name) => {
    if (editor.moved !== undefined && name === editor.name) editor.moved = undefined
    if (name !== undefined) void editor.open(name)
    else if (editor.history !== undefined && editor.name !== undefined)
      void router.replace({ name: 'workspace', params: { recipe: editor.name } })
  },
  { immediate: true },
)

/** The recipe shown: the one asked for, once it is open, or the one begun from nothing; or the one
 * saved under another name from this address, until the address follows. */
const shown = computed(() =>
  editor.recipe !== undefined &&
  (editor.name === asked.value || (editor.moved !== undefined && editor.moved.from === asked.value))
    ? editor.recipe
    : undefined,
)
watch(
  () => editor.moved,
  (moved) =>
    moved !== undefined &&
    editor.name !== undefined &&
    void router.replace({ name: 'workspace', params: { recipe: editor.name } }),
)

/** Where the page was going when it asked whether to drop the changes: a recipe, or a new one. */
let leaving: { to: RouteLocationRaw } | { begin: true } | undefined
const asking = ref(false)
function ask(going: NonNullable<typeof leaving>): void {
  leaving = going
  asking.value = true
}
let dropping = false
onBeforeRouteUpdate((to) => {
  const name = String(to.params.recipe ?? '') || undefined
  if (dropping || !editor.unsaved || name === undefined || name === editor.name) return true
  ask({ to: to.fullPath })
  return false
})

async function drop(): Promise<void> {
  const going = leaving
  leaving = undefined
  if (going === undefined) return
  if ('begin' in going) return start()
  dropping = true
  try {
    await router.push(going.to)
  } finally {
    dropping = false
  }
}
const stock = computed(
  () => recipes.value?.some((one) => one.stock && one.name === editor.name) ?? false,
)

function begin(): void {
  if (editor.unsaved) ask({ begin: true })
  else start()
}

function start(): void {
  editor.begin()
  if (asked.value !== undefined) void router.push({ name: 'workspace' })
}
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('tabs.workspace.title') }}</h1>
      <RecipeLibrary :recipes="recipes" @begin="begin" @run="run" />
      <RecipeRuns :runs="runs.all" />
      <p class="elsewhere">
        <RouterLink :to="{ name: 'reports' }">{{ t('recipes.toReports') }}</RouterLink>
      </p>
    </template>
    <RecipeEditor v-if="shown" :recipe="shown" :stock="stock" :library="recipes ?? []" @run="run" />
    <p v-else-if="editor.reading" class="waiting" role="status">
      {{ t('recipes.opening', { name: editor.reading }) }}
    </p>
    <p v-else-if="editor.unread && asked" class="unread" role="alert">
      {{ t('recipes.unopened', { name: asked, why: editor.unread }) }}
    </p>
    <p v-else class="waiting">{{ t('recipes.choose') }}</p>
    <AlertDialog
      v-model:open="asking"
      :title="t('recipes.leave.title', { name: editor.recipe?.name || t('recipes.untitled') })"
      :description="t('recipes.leave.description')"
      :confirm="t('recipes.leave.confirm')"
      danger
      @confirm="drop"
    />
    <RunDialog v-model:open="runOpen" :recipe="running" />
  </PaneLayout>
</template>

<style scoped>
.elsewhere {
  margin: 0;
}

.waiting {
  color: var(--text-muted);
}

.unread {
  color: var(--danger);
}
</style>
