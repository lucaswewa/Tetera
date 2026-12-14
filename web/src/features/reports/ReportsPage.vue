<script setup lang="ts">
// The reports page (P4.10d‴), the Workspace's: the templates in its pane, and beside them the open
// template in the editor, at its own address, `#/reports/<name>`, or one begun from nothing at
// `#/reports`, as the recipes are in the Workspace (P4.09a′). The open template is kept as the page
// is left. Opening another, or *New template*, while the open one has changes asks first; one saved
// under another name goes to that name's address. The Workspace's recipes are a link away.
// *Make on…*, from a template's row or the editor, makes it of datasets, and the reports made are
// followed in the pane (P4.10d⁗).
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { onBeforeRouteUpdate, useRoute, useRouter, type RouteLocationRaw } from 'vue-router'
import AlertDialog from '../../ui/AlertDialog.vue'
import PaneLayout from '../../ui/PaneLayout.vue'
import { useProperty } from '../../api/live'
import { useTemplateEditor } from './editor'
import { useTemplates } from './library'
import MakeDialog from './MakeDialog.vue'
import { useMade, type Job } from './made'
import ReportsMade from './ReportsMade.vue'
import TemplateEditor from './TemplateEditor.vue'
import TemplateLibrary from './TemplateLibrary.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const editor = useTemplateEditor()
const templates = useTemplates()
const made = useMade()
const active = useProperty('jobs', 'active')
watch(
  () => active.state.value?.value as Job[] | undefined,
  (now) => now && made.follow(now),
  { immediate: true },
)
/** The template *Make on…* is for, and whether its dialog is open. */
const making = ref<string>()
const makeOpen = ref(false)
function make(template: string): void {
  making.value = template
  makeOpen.value = true
}

/** The template whose address this is, if it is one's. */
const asked = computed(() => String(route.params.template ?? '') || undefined)

watch(
  asked,
  (name) => {
    if (editor.moved !== undefined && name === editor.name) editor.moved = undefined
    if (name !== undefined) void editor.open(name)
    else if (editor.history !== undefined && editor.name !== undefined)
      void router.replace({ name: 'reports', params: { template: editor.name } })
  },
  { immediate: true },
)

/** The template shown: the one asked for, once it is open, or the one begun from nothing; or the
 * one saved under another name from this address, until the address follows. */
const shown = computed(() =>
  editor.template !== undefined &&
  (editor.name === asked.value || (editor.moved !== undefined && editor.moved.from === asked.value))
    ? editor.template
    : undefined,
)
watch(
  () => editor.moved,
  (moved) =>
    moved !== undefined &&
    editor.name !== undefined &&
    void router.replace({ name: 'reports', params: { template: editor.name } }),
)

/** Where the page was going when it asked whether to drop the changes: a template, or a new one. */
let leaving: { to: RouteLocationRaw } | { begin: true } | undefined
const asking = ref(false)
function ask(going: NonNullable<typeof leaving>): void {
  leaving = going
  asking.value = true
}
let dropping = false
onBeforeRouteUpdate((to) => {
  const name = String(to.params.template ?? '') || undefined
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
  () => templates.value?.some((one) => one.stock && one.name === editor.name) ?? false,
)

function begin(): void {
  if (editor.unsaved) ask({ begin: true })
  else start()
}

function start(): void {
  editor.begin()
  if (asked.value !== undefined) void router.push({ name: 'reports' })
}
</script>

<template>
  <PaneLayout>
    <template #pane>
      <h1>{{ t('reports.page') }}</h1>
      <p class="elsewhere">
        <RouterLink :to="{ name: 'workspace' }">{{ t('reports.toRecipes') }}</RouterLink>
      </p>
      <TemplateLibrary :templates="templates" @begin="begin" @make="make" />
      <ReportsMade />
    </template>
    <TemplateEditor
      v-if="shown"
      :template="shown"
      :stock="stock"
      :library="templates ?? []"
      @make="make"
    />
    <p v-else-if="editor.reading" class="waiting" role="status">
      {{ t('reports.opening', { name: editor.reading }) }}
    </p>
    <p v-else-if="editor.unread && asked" class="unread" role="alert">
      {{ t('reports.unopened', { name: asked, why: editor.unread }) }}
    </p>
    <p v-else class="waiting">{{ t('reports.choose') }}</p>
    <AlertDialog
      v-model:open="asking"
      :title="t('reports.leave.title', { name: editor.template?.name || t('reports.untitled') })"
      :description="t('reports.leave.description')"
      :confirm="t('reports.leave.confirm')"
      danger
      @confirm="drop"
    />
    <MakeDialog v-model:open="makeOpen" :template="making" />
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
