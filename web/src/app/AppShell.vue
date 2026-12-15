<script setup lang="ts">
// The app's frame (P4.04a, OScope's ADR-0048): the rail, then the tab the route names, in its
// boundary, the window named after it. While the server is away, a page takes the tab's place
// and the tab is kept behind it, hidden. A tab whose page couldn't be loaded is asked for again
// when the server is back. The digits open the tabs; after a change of tab, its heading takes the
// focus; and a button, first for Tab, skips to the content. At the rail's foot, the Status
// Indicator opens the status panel beside the rail (P4.04b); and each job's end is a notice
// (P4.04b′).
import { computed, onBeforeUnmount, onMounted, ref, watch, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { RouterView, useRoute, useRouter } from 'vue-router'
import { useConnection } from '../api/connection'
import { useAway } from '../features/shell/away'
import ConnectionWord from '../features/shell/ConnectionWord.vue'
import ServerAway from '../features/shell/ServerAway.vue'
import ShellRail from '../features/shell/ShellRail.vue'
import StatusIndicator from '../features/status/StatusIndicator.vue'
import { useUnread } from '../features/notices/unread'
import { useJobEnds } from '../features/jobs/ends'
import TabBoundary, { type Unloaded } from '../features/shell/TabBoundary.vue'
import { nameWindow } from '../host/title'
import StatusPanel from './StatusPanel.vue'
import { TABS, tabNamed, type TabName } from './tabs'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const connection = useConnection()
const state = connection.state
const away = useAway(() => state.value)

const tab = computed(() => tabNamed(route.meta.tab ?? route.name))
const title = (name: TabName) => t(`tabs.${name}.title`)
const items = computed(() =>
  TABS.map(({ name, icon, place }) => ({ name, icon, place, label: t(`tabs.${name}.label`) })),
)

watchEffect(() =>
  nameWindow(
    tab.value === undefined ? t('app.name') : t('shell.window', { tab: title(tab.value.name) }),
  ),
)

// A tab whose page couldn't be loaded, until another navigation ends.
const unloaded = ref<Unloaded & { to: string }>()
const forget = [
  router.onError((error: unknown, to) => {
    const failed = tabNamed(to.name)
    unloaded.value = {
      to: to.fullPath,
      tab: failed === undefined ? to.fullPath : title(failed.name),
      message: error instanceof Error ? error.message : String(error),
    }
  }),
  router.afterEach(() => (unloaded.value = undefined)),
]

/** Asks again for the tab whose page couldn't be loaded; a failure is told by `onError`. */
function again() {
  if (unloaded.value !== undefined) router.push(unloaded.value.to).catch(() => undefined)
}

watch(state, (now) => {
  if (now === 'online') again()
})

// The status panel, and the indicator the focus goes back to as it closes.
const PANEL = 'status-panel'
const panelOpen = ref(false)
const indicator = ref<{ $el: HTMLElement }>()
const unread = useUnread()
useJobEnds()

function closePanel() {
  panelOpen.value = false
  indicator.value?.$el.focus()
}

const main = ref<HTMLElement>()
const area = ref<HTMLElement>()

/** Focus to the tab's heading, or the page without a server's; to the content, without one. */
function toContent() {
  const shown = away.value ? main.value : area.value
  const heading = shown?.querySelector<HTMLElement>('h1') ?? main.value
  if (heading === undefined) return
  if (!heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1')
  heading.focus()
}

watch(() => route.name, toContent, { flush: 'post' })

/** Where a digit is someone else's: a field, a list or menu open, or a dialog. */
const THEIRS =
  'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="listbox"], [role="menu"], [role="dialog"], [role="alertdialog"]'

/** The digits 1 to 8 open the rail's tabs, in its order. */
function digit(event: KeyboardEvent) {
  if (event.defaultPrevented || event.repeat) return
  if (event.altKey || event.ctrlKey || event.metaKey) return
  if (!/^[1-9]$/.test(event.key)) return
  const chosen = TABS[Number(event.key) - 1]
  if (chosen === undefined) return
  if (event.target instanceof Element && event.target.closest(THEIRS) !== null) return
  event.preventDefault()
  router.push({ name: chosen.name }).catch(() => undefined)
}

onMounted(() => window.addEventListener('keydown', digit))
onBeforeUnmount(() => {
  window.removeEventListener('keydown', digit)
  for (const stop of forget) stop()
})
</script>

<template>
  <div class="shell">
    <button type="button" class="skip" @click="toContent">{{ t('shell.skip') }}</button>
    <nav class="rail">
      <ShellRail :items="items" :chosen="tab?.name" :label="t('shell.tabs')" />
      <StatusIndicator
        ref="indicator"
        :open="panelOpen"
        :unread="unread.unread"
        :controls="PANEL"
        @toggle="panelOpen ? closePanel() : (panelOpen = true)"
      />
      <ConnectionWord />
    </nav>
    <StatusPanel v-if="panelOpen" :id="PANEL" @close="closePanel" />
    <main ref="main" class="content" tabindex="-1">
      <ServerAway v-if="away" :lost="state === 'lost'" :restarting="connection.restarting.value" />
      <div v-show="!away" ref="area" class="area">
        <TabBoundary
          :key="String(route.name)"
          :tab="tab === undefined ? '' : title(tab.name)"
          :unloaded="unloaded"
          @again="again"
        >
          <RouterView />
        </TabBoundary>
      </div>
    </main>
  </div>
</template>

<style scoped>
.shell {
  display: grid;
  grid-template-columns: 84px minmax(0, 1fr);
  block-size: 100vh;
}

.rail {
  display: flex;
  flex-direction: column;
  overflow-y: auto;
  padding-block: var(--space-2);
  background: var(--surface-rail);
}

.content {
  min-block-size: 0;
  overflow: auto;
}

.content:focus {
  outline: none;
}

.area {
  block-size: 100%;
}

.skip {
  position: absolute;
  inset-block-start: var(--space-2);
  inset-inline-start: var(--space-2);
  z-index: 1;
  padding: var(--space-2) var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-control);
  background: var(--surface-raised);
}

.skip:not(:focus) {
  inline-size: 1px;
  block-size: 1px;
  padding: 0;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
</style>
