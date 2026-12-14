<script setup lang="ts">
// The Extensions section (P4.11b″): each extension installed, its name, version, publisher,
// licence and kind, and what it adds; what this start did with it, and why if it failed; and,
// when the next start will differ, what that does. Each is enabled, disabled or removed, every
// change waiting for the next start (P4.11a's restart, above the section); a removal is undone by
// *Keep* until then. A package, a `.tetx`, is chosen and sent to the extensions' own route
// through `api/`, its bytes told as they go, and cancelled if asked; then what it installed is
// said. None of the extensions' properties is observed: they are read every 5 s, and at once
// after a change, with the settings, whose restart lists it. One change at a time; a refusal
// shows by its extension, or by the package, in the server's words.
import { computed, ref, shallowRef, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useProperty, useThings } from '../../api/live'
import { install, type Installed as Uploaded } from '../../api/uploads'
import Button from '../../ui/Button.vue'
import { bytes } from '../../ui/bytes'
import {
  ACTIONS,
  EVERY,
  knownKind,
  PACKAGE,
  rowsOf,
  type About,
  type Change,
  type Installed,
  type Pending,
  type Planned,
  type Row,
  type Start,
} from './extensions'

const { t } = useI18n()
const api = useApi()
const things = useThings()
const installedRead = useProperty('extensions', 'installed', EVERY)
const planRead = useProperty('extensions', 'plan', EVERY)
const pendingRead = useProperty('extensions', 'pending', EVERY)
const installed = computed(() => installedRead.state.value?.value as Installed[] | undefined)
const plan = computed(() => planRead.state.value?.value as Planned[] | undefined)
const pending = computed(() => pendingRead.state.value?.value as Pending[] | undefined)
/** Why the extensions couldn't be read, the last time they were. */
const unread = computed(
  () =>
    installedRead.state.value?.unread ??
    planRead.state.value?.unread ??
    pendingRead.state.value?.unread,
)

/** What each extension's manifest said, the last time it was read: one asked to be removed isn't
 * read again, and keeps its name. */
const abouts = shallowRef<ReadonlyMap<string, About>>(new Map())
watch(installed, (now) => {
  const seen = new Map(abouts.value)
  for (const one of now ?? []) if (one.about) seen.set(one.id, one.about)
  abouts.value = seen
})

const rows = computed(() => {
  if (installed.value === undefined || plan.value === undefined || pending.value === undefined)
    return undefined
  return rowsOf(installed.value, plan.value, pending.value, abouts.value)
})

/** What may be asked, while something is: a change or a package. */
const asking = ref<string>()
/** Why the last change, by its extension's id, or the package, `install`, was refused. */
const refused = ref<Partial<Record<string, string>>>({})

/** Reads the extensions again, and the settings, whose restart lists what waits. */
const readAgain = () =>
  Promise.all([things.thing('extensions')?.read(), things.thing('settings')?.read('settings')])

/** Asks for `change` of `row`. */
async function ask(row: Row, change: Change): Promise<void> {
  asking.value = row.id
  refused.value = {}
  sent.value = undefined
  try {
    await act(api, `/extensions/${ACTIONS[change]}`, { id: row.id })
  } catch (error) {
    refused.value = { [row.id]: error instanceof Error ? error.message : String(error) }
  } finally {
    asking.value = undefined
  }
  await readAgain()
}

/** The package's chooser. */
const choosing = ref<HTMLInputElement>()
/** The package on its way: its name, and its bytes sent of all. */
const sending = ref<{ name: string; sent: number; of: number }>()
/** How to cancel it. */
let stop: AbortController | undefined
/** What the last package installed. */
const sent = ref<Uploaded>()
const progress = useId()

/** Sends the package chosen, and says what it installed. */
async function chosen(event: Event): Promise<void> {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (file === undefined) return
  asking.value = PACKAGE
  refused.value = {}
  sent.value = undefined
  sending.value = { name: file.name, sent: 0, of: file.size }
  stop = new AbortController()
  try {
    sent.value = await install(api, file, {
      signal: stop.signal,
      sent: (bytesSent, of) => (sending.value = { name: file.name, sent: bytesSent, of }),
    })
  } catch (error) {
    const kind = (error as { kind?: unknown }).kind
    if (kind !== 'aborted')
      refused.value = { [PACKAGE]: error instanceof Error ? error.message : String(error) }
  } finally {
    sending.value = undefined
    stop = undefined
    asking.value = undefined
  }
  await readAgain()
}

/** What the last package installed, in words, by its extension's name once it is read. */
const installedWords = computed(() => {
  const one = sent.value
  if (one === undefined) return undefined
  const name = rows.value?.find((row) => row.id === one.id)?.name ?? one.id
  return t(one.changed ? 'extensions.install.done' : 'extensions.install.same', {
    name,
    version: one.version,
  })
})

/** Who made `row`, under what licence, and its kind, as far as its manifest says. */
const by = (row: Row) =>
  [
    row.publisher,
    row.license,
    row.kind !== undefined && knownKind(row.kind) ? t(`extensions.kinds.${row.kind}`) : row.kind,
  ]
    .filter((one) => one !== undefined && one !== '')
    .join(' · ')

/** What a start did, or will do, in words: its version if it isn't the one installed, and why. */
function startWords(start: Start | undefined, row: Row, when: 'now' | 'next'): string {
  if (start === undefined) return t('extensions.since')
  const does = t(`extensions.${when === 'now' ? 'did' : 'will'}.${start.does}`)
  const words =
    start.version === row.next.version
      ? does
      : t('extensions.another', { does, version: start.version })
  return start.why === undefined ? words : t('extensions.why', { start: words, why: start.why })
}
</script>

<template>
  <div class="extensions" data-extensions>
    <fieldset class="group" data-group="install">
      <legend>{{ t('extensions.install.title') }}</legend>
      <p class="hint">{{ t('extensions.install.about') }}</p>
      <div class="buttons">
        <Button
          kind="primary"
          :label="t('extensions.install.choose')"
          :disabled="asking !== undefined"
          @click="choosing?.click()"
        />
        <input
          ref="choosing"
          class="chooser"
          type="file"
          :accept="PACKAGE"
          tabindex="-1"
          aria-hidden="true"
          data-choose
          @change="chosen"
        />
      </div>
      <div v-if="sending" class="sending" data-sending>
        <label :for="progress">{{ t('extensions.install.sending', { name: sending.name }) }}</label>
        <progress :id="progress" :value="sending.sent" :max="sending.of" />
        <span class="bytes">
          {{ t('extensions.install.sent', { sent: bytes(sending.sent), of: bytes(sending.of) }) }}
        </span>
        <Button :label="t('extensions.install.cancel')" @click="stop?.abort()" />
      </div>
      <p v-if="installedWords" class="done" role="status">{{ installedWords }}</p>
      <p v-if="refused[PACKAGE]" class="refused" role="alert">
        {{ t('extensions.install.refused', { why: refused[PACKAGE] }) }}
      </p>
    </fieldset>
    <p v-if="rows === undefined && unread !== undefined" class="unread" role="alert">
      {{ t('extensions.unread', { why: unread }) }}
    </p>
    <p v-else-if="rows === undefined" class="waiting" role="status">
      {{ t('extensions.reading') }}
    </p>
    <p v-else-if="rows.length === 0" class="none">{{ t('extensions.none') }}</p>
    <ul v-else class="list">
      <li
        v-for="row in rows"
        :key="row.id"
        :data-extension="row.id"
        :data-waits="row.waits || undefined"
      >
        <div class="title">
          <h3>{{ row.name }}</h3>
          <span class="version">{{ t('extensions.version', { version: row.next.version }) }}</span>
          <span v-if="row.waits" class="waits">{{ t('extensions.waits') }}</span>
        </div>
        <p v-if="by(row) !== ''" class="by">{{ by(row) }}</p>
        <p v-if="row.description" class="description">{{ row.description }}</p>
        <dl class="facts">
          <div v-for="one in row.adds" :key="one.kind" :data-adds="one.kind">
            <dt>{{ t(`extensions.adds.${one.kind}`) }}</dt>
            <dd>{{ one.names.join(', ') }}</dd>
          </div>
          <div data-start="now">
            <dt>{{ t('extensions.now') }}</dt>
            <dd>{{ startWords(row.now, row, 'now') }}</dd>
          </div>
          <div v-if="row.waits" data-start="next">
            <dt>{{ t('extensions.next') }}</dt>
            <dd>{{ startWords(row.next, row, 'next') }}</dd>
          </div>
        </dl>
        <div class="buttons">
          <Button
            v-for="change in row.changes"
            :key="change"
            :kind="change === 'remove' ? 'danger' : 'outlined'"
            :label="t(`extensions.changes.${change}`)"
            :aria-label="t(`extensions.changeOne.${change}`, { name: row.name })"
            :disabled="asking !== undefined"
            :data-change="change"
            @click="ask(row, change)"
          />
        </div>
        <p v-if="refused[row.id]" class="refused" role="alert">
          {{ t('extensions.refused', { why: refused[row.id] }) }}
        </p>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.extensions {
  display: grid;
  gap: var(--space-4);
  max-inline-size: 48rem;
}

.group {
  display: grid;
  gap: var(--space-3);
  margin: 0;
  padding: var(--space-4);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

legend {
  padding: 0 var(--space-1);
  font-weight: var(--weight-semibold);
}

.chooser {
  display: none;
}

.buttons,
.sending,
.title {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
  align-items: center;
}

.sending progress {
  inline-size: 12rem;
  accent-color: var(--accent-fill);
}

.list {
  display: grid;
  gap: var(--space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}

.list li {
  display: grid;
  gap: var(--space-2);
  padding: var(--space-4);
  border: 1px solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

.list li[data-waits] {
  border-color: var(--warning);
}

h3 {
  margin: 0;
  font-size: var(--font-size-body);
  font-weight: var(--weight-semibold);
}

.version,
.by,
.bytes {
  color: var(--text-muted);
}

.waits {
  color: var(--warning);
  font-weight: var(--weight-semibold);
}

.facts {
  display: grid;
  gap: var(--space-1);
  margin: 0;
}

.facts div {
  display: flex;
  gap: var(--space-2);
}

.facts dt {
  min-inline-size: 8rem;
  font-weight: var(--weight-semibold);
}

.facts dd {
  margin: 0;
}

p {
  margin: 0;
}

.hint,
.none,
.waiting {
  color: var(--text-muted);
}

.unread,
.refused {
  color: var(--danger);
}
</style>
