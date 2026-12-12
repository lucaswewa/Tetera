<script setup lang="ts">
// The notices on the page (ADR-0038), the app's one region of them: at the bottom right, over
// the page. Each is a stripe of its level's colour, its icon, its text and a bare close button.
// They are read out as they show, without taking the focus: politely, but at once for a warning
// or a failure (WCAG 4.1.3). F8 takes the focus to the first; Escape closes only the notice that
// holds it, and the focus passes to the next, or back where it was. Under the pointer or holding
// the focus, their time stops. Ours, not reka-ui's: its notices each closed on any Escape in the
// window, and let the focus fall to the page when the one that held it went (OScope's finding).
import { VisuallyHidden } from 'reka-ui'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import Icon from './Icon.vue'
import IconButton from './IconButton.vue'
import { useNotices, type Level, type Notice } from './notices'

const notices = useNotices()
const { t } = useI18n()
const list = ref<HTMLElement>()
/** Each notice is named by its text, its level first: a list's item isn't named by what it holds. */
const ids = useId()

/** What is read out: politely, or at once. Each new notice replaces what was there. */
const said = ref({ polite: '', urgent: '' })
const URGENT: ReadonlySet<Level> = new Set(['warning', 'failure'])
watch(
  () => notices.shown,
  (now, before) => {
    const known = new Set(before.map((notice) => notice.id))
    const fresh = now.filter((notice) => !known.has(notice.id))
    const polite = fresh.filter((notice) => !URGENT.has(notice.level)).map((n) => n.text)
    const urgent = fresh.filter((notice) => URGENT.has(notice.level)).map((n) => n.text)
    if (polite.length > 0) said.value.polite = polite.join(' ')
    if (urgent.length > 0) said.value.urgent = urgent.join(' ')
  },
)

/** Where the focus was before it came to the notices, to give it back to. */
let returnTo: HTMLElement | null = null
const pointed = ref(false)
const focused = ref(false)
// A move of the focus within them is a focusout and a focusin in one tick: no change seen.
const looked = computed(() => pointed.value || focused.value)
watch(looked, (now) => (now ? notices.pause() : notices.resume()))

/** Remembers `from`, if it is outside the notices, as where the focus goes back to. */
function remember(from: EventTarget | null) {
  if (from instanceof HTMLElement && !list.value?.contains(from)) returnTo = from
}

function entered(event: FocusEvent) {
  remember(event.relatedTarget)
  focused.value = true
}

const items = () => [...(list.value?.querySelectorAll<HTMLElement>('.notice') ?? [])]

/** Closes `notice`; if it held the focus, the focus goes to the next, or back where it was. */
async function close(notice: Notice) {
  const at = notices.shown.findIndex((shown) => shown.id === notice.id)
  const held = list.value?.contains(document.activeElement) === true
  notices.close(notice.id)
  if (!held) return
  await nextTick()
  const rest = items()
  const next = rest[Math.min(at, rest.length - 1)]
  if (next !== undefined) next.focus()
  else {
    focused.value = false
    returnTo?.focus()
    returnTo = null
  }
}

function key(event: KeyboardEvent) {
  if (event.key !== 'F8' || event.altKey || event.ctrlKey || event.metaKey) return
  const first = items()[0]
  if (first === undefined) return
  event.preventDefault()
  first.focus()
}

onMounted(() => window.addEventListener('keydown', key))
onBeforeUnmount(() => window.removeEventListener('keydown', key))
</script>

<template>
  <VisuallyHidden as="div" aria-live="polite" data-said="polite">{{ said.polite }}</VisuallyHidden>
  <VisuallyHidden as="div" aria-live="assertive" data-said="urgent">{{
    said.urgent
  }}</VisuallyHidden>
  <section
    v-show="notices.shown.length > 0"
    class="notices"
    :aria-label="t('overlays.notices')"
    @pointerenter="pointed = true"
    @pointerleave="pointed = false"
  >
    <ol ref="list" @focusin="entered" @focusout="focused = false">
      <li
        v-for="notice in notices.shown"
        :key="notice.id"
        :aria-labelledby="`${ids}-${notice.id}`"
        class="notice"
        :class="notice.level"
        :data-level="notice.level"
        tabindex="0"
        @keydown.esc.prevent="close(notice)"
      >
        <Icon :name="notice.level" class="level" />
        <span :id="`${ids}-${notice.id}`" class="text">
          <VisuallyHidden>{{ t(`overlays.levels.${notice.level}`) }}:</VisuallyHidden>
          {{ notice.text }}
        </span>
        <IconButton icon="close" :label="t('overlays.close')" @click="close(notice)" />
      </li>
    </ol>
  </section>
</template>

<style scoped>
.notices {
  position: fixed;
  inset-block-end: var(--space-4);
  inset-inline-end: var(--space-4);
  width: min(24rem, calc(100vw - 2 * var(--space-4)));
}

ol {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

.notice {
  display: grid;
  grid-template-columns: auto 1fr auto;
  gap: var(--space-2);
  align-items: start;
  padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-inline-start: var(--space-1) solid var(--stripe);
  border-radius: var(--radius-raised);
  background: var(--surface-raised);
  box-shadow: var(--shadow-float);
  color: var(--text);
}

.info {
  --stripe: var(--accent-text);
}

.success {
  --stripe: var(--success);
}

.warning {
  --stripe: var(--warning);
}

.failure {
  --stripe: var(--danger);
}

.level {
  margin-block-start: calc((var(--control) - var(--icon)) / 2);
  color: var(--stripe);
}

.text {
  align-self: center;
  padding-block: var(--space-1);
}
</style>
