<script setup lang="ts">
// The Workspace tab (P4.09a′): the recipes' library in its pane, and beside it the open recipe in
// the editor, at its own address, `#/workspace/<name>`, or one begun from nothing at
// `#/workspace`. The open recipe is kept as the tab is left: coming back to `#/workspace` comes
// back to it. A feature's page for now; the Workspace's later parts are joined to it in `app/`.
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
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
    if (name !== undefined) void editor.open(name)
    else if (editor.history !== undefined && editor.name !== undefined)
      void router.replace({ name: 'workspace', params: { recipe: editor.name } })
  },
  { immediate: true },
)

/** The recipe shown: the one asked for, once it is open, or the one begun from nothing. */
const shown = computed(() =>
  editor.recipe !== undefined && editor.name === asked.value ? editor.recipe : undefined,
)
const stock = computed(
  () => recipes.value?.some((one) => one.stock && one.name === editor.name) ?? false,
)

function begin(): void {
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
    <RecipeEditor v-if="shown" :recipe="shown" :stock="stock" />
    <p v-else-if="editor.reading" class="waiting" role="status">
      {{ t('recipes.opening', { name: editor.reading }) }}
    </p>
    <p v-else-if="editor.unread && asked" class="unread" role="alert">
      {{ t('recipes.unopened', { name: asked, why: editor.unread }) }}
    </p>
    <p v-else class="waiting">{{ t('recipes.choose') }}</p>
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
