<script setup lang="ts">
// The Workspace tab (P4.09a′): the recipes' library in its pane, and beside it the open recipe in
// the editor, at its own address, `#/workspace/<name>`, or one begun from nothing at
// `#/workspace`. The open recipe is kept as the tab is left: coming back to `#/workspace` comes
// back to it. A feature's page for now; the Workspace's later parts are joined to it in `app/`.
// Opening another recipe, or *New recipe*, while the open one has changes asks first (P4.09a‴);
// one saved under another name goes to that name's address.
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteUpdate, useRoute, useRouter, type RouteLocationRaw } from 'vue-router'
import AlertDialog from '../../ui/AlertDialog.vue'
import PaneLayout from '../../ui/PaneLayout.vue'
import { useEditor } from './editor'
import { useLibrary } from './library'
import RecipeEditor from './RecipeEditor.vue'
import RecipeLibrary from './RecipeLibrary.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const editor = useEditor()
const recipes = useLibrary()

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
      <RecipeLibrary :recipes="recipes" @begin="begin" />
    </template>
    <RecipeEditor v-if="shown" :recipe="shown" :stock="stock" :library="recipes ?? []" />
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
  </PaneLayout>
</template>

<style scoped>
.waiting {
  color: var(--text-muted);
}

.unread {
  color: var(--danger);
}
</style>
