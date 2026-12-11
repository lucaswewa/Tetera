<script setup lang="ts">
// The developer's page of Things (P4.03a′, ADR-0039): the Things from their descriptions, and
// the one at `#/dev/things/<name>` at work through the client: its properties read, a writable
// one written as JSON, and its actions run with an input in JSON, followed to their end, and
// cancelled while they run. What the server refuses is shown in its words. Leaving the page
// cancels what it still follows, as any caller's abort does. Above them, the connection's state
// (P4.03b).
import { computed, onUnmounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { cancel, follow } from '../../api/actions'
import { ApiError } from '../../api/errors'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import {
  descriptions,
  formFor,
  readAt,
  startAt,
  writeAt,
  type ThingDescription,
} from '../../api/things'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import TextField from '../../ui/TextField.vue'

/** A property as the page has it: its value read, or why not; and a value to write. */
interface PropertyState {
  value?: unknown
  unread?: string
  draft: string
  refusal?: string
}

/** An action as the page has it: its input, and its last run. */
interface ActionState {
  input: string
  status?: 'running' | 'completed' | 'failed' | 'cancelled'
  said?: string
  invocation?: string
}

const { t } = useI18n()
const api = useApi()
const route = useRoute()
const things = ref<Record<string, ThingDescription>>()
const unread = ref('')
const connection = useConnection()
/** The connection's state in words, a mismatch with both versions. */
const connectionSaid = computed(() =>
  t(`thingsPage.connection.${connection.state.value}`, {
    server: connection.version.value ?? '',
    app: connection.wanted,
  }),
)
const properties = reactive<Record<string, PropertyState>>({})
const actions = reactive<Record<string, ActionState>>({})
const leaving = new AbortController()
onUnmounted(() => leaving.abort())

const chosen = computed(() => {
  const name = route.params.thing
  return typeof name === 'string' && name !== '' ? name : undefined
})
const thing = computed(() =>
  chosen.value === undefined ? undefined : things.value?.[chosen.value],
)
const key = (name: string) => `${chosen.value ?? ''}/${name}`
// Each state is made when its Thing is chosen, before it is shown, and read through the
// reactive record, so that what changes it is seen.
const property = (name: string) => properties[key(name)] as PropertyState
const action = (name: string) => actions[key(name)] as ActionState

/** The states of `described`'s properties and actions, made once. */
function prepare(described: ThingDescription) {
  for (const name of Object.keys(described.properties ?? {})) {
    properties[key(name)] ??= { draft: '' }
  }
  for (const name of Object.keys(described.actions ?? {})) actions[key(name)] ??= { input: '{}' }
}

/** What failed, in the server's words, or the thrown error's. */
const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

/** `text` as JSON: its value, or why it isn't JSON, said on `refuse`. */
function parsed(text: string, refuse: (said: string) => void): { value: unknown } | undefined {
  try {
    return { value: JSON.parse(text) as unknown }
  } catch (e) {
    refuse(t('thingsPage.notJson', { why: why(e) }))
    return undefined
  }
}

/** Reads each of the chosen Thing's properties that can be read. */
async function readAll() {
  const described = thing.value
  if (described === undefined) return
  const reads = Object.entries(described.properties ?? {}).map(async ([name, affordance]) => {
    const path = formFor(affordance, 'readproperty')
    if (path === undefined || affordance.writeOnly === true) return
    const state = property(name)
    try {
      state.value = await readAt(api, path, { signal: leaving.signal })
      state.unread = undefined
      if (state.draft === '') state.draft = JSON.stringify(state.value)
    } catch (e) {
      state.unread = t('thingsPage.unreadValue', { message: why(e) })
    }
  })
  await Promise.all(reads)
}

/** Writes the property `name`'s new value, then reads the Thing again. */
async function write(name: string) {
  const affordance = thing.value?.properties?.[name]
  const path = affordance && formFor(affordance, 'writeproperty')
  if (path === undefined) return
  const state = property(name)
  const given = parsed(state.draft, (said) => (state.refusal = said))
  if (given === undefined) return
  try {
    await writeAt(api, path, given.value, { signal: leaving.signal })
    state.refusal = undefined
  } catch (e) {
    state.refusal = why(e)
  }
  await readAll()
}

/** Runs the action `name` with its input, follows it to its end, then reads the Thing again. */
async function run(name: string) {
  const affordance = thing.value?.actions?.[name]
  const path = affordance && formFor(affordance, 'invokeaction')
  if (path === undefined) return
  const state = action(name)
  const given = parsed(state.input, (said) => {
    state.status = 'failed'
    state.said = said
  })
  if (given === undefined) return
  state.status = 'running'
  state.said = undefined
  try {
    const started = await startAt(api, path, given.value, { signal: leaving.signal })
    state.invocation = started.id
    const output = await follow(api, started, { signal: leaving.signal })
    state.status = 'completed'
    state.said = JSON.stringify(output) ?? 'null'
  } catch (e) {
    const cancelled = e instanceof ApiError && e.kind === 'cancelled'
    state.status = cancelled ? 'cancelled' : 'failed'
    state.said = cancelled ? undefined : why(e)
  } finally {
    state.invocation = undefined
  }
  if (!leaving.signal.aborted) await readAll()
}

/** Asks the server to cancel the action `name`'s run: its follower sees it end. */
async function stop(name: string) {
  const id = action(name).invocation
  if (id !== undefined) await cancel(api, id).catch(() => undefined)
}

/** What an action's last run said. */
function status(state: ActionState): string {
  switch (state.status) {
    case undefined:
      return ''
    case 'running':
      return t('thingsPage.status.running')
    case 'cancelled':
      return t('thingsPage.status.cancelled')
    case 'completed':
      return t('thingsPage.status.completed', { output: state.said ?? '' })
    case 'failed':
      return t('thingsPage.status.failed', { message: state.said ?? '' })
  }
}

/** A property's value, as JSON. */
function shown(name: string): string {
  const state = property(name)
  if (state.unread !== undefined) return state.unread
  return 'value' in state ? JSON.stringify(state.value) : t('thingsPage.reading')
}

descriptions(api, { signal: leaving.signal })
  .then((read) => (things.value = read))
  .catch((e: unknown) => (unread.value = t('thingsPage.unread', { message: why(e) })))
watch(
  thing,
  (described) => {
    if (described === undefined) return
    prepare(described)
    void readAll()
  },
  { immediate: true },
)
</script>

<template>
  <main class="things">
    <h1>{{ t('thingsPage.title') }}</h1>
    <p class="intro">{{ t('thingsPage.intro') }}</p>
    <p class="connection" role="status" :data-state="connection.state.value">
      <span class="dot" aria-hidden="true"></span>
      {{ t('thingsPage.connection.label', { state: connectionSaid }) }}
    </p>
    <p v-if="unread !== ''" class="unread" role="alert">{{ unread }}</p>

    <nav v-if="things" :aria-label="t('thingsPage.things')">
      <ul class="names">
        <li v-for="(_, name) in things" :key="name">
          <RouterLink :to="{ name: 'things', params: { thing: name } }">{{ name }}</RouterLink>
        </li>
      </ul>
    </nav>

    <p v-if="things && chosen === undefined">{{ t('thingsPage.choose') }}</p>
    <p v-else-if="things && thing === undefined">
      {{ t('thingsPage.unknown', { name: chosen }) }}
    </p>

    <section v-if="thing" :key="chosen" class="thing" :data-thing="chosen">
      <h2>{{ chosen }}</h2>
      <p v-if="thing.description" class="intro">{{ thing.description }}</p>
      <div>
        <Button :label="t('thingsPage.readAgain')" data-control="read-again" @click="readAll" />
      </div>

      <h3>{{ t('thingsPage.properties') }}</h3>
      <p v-if="Object.keys(thing.properties ?? {}).length === 0">
        {{ t('thingsPage.noProperties') }}
      </p>
      <table v-else>
        <colgroup>
          <col class="name" />
          <col class="value" />
          <col class="new" />
        </colgroup>
        <thead>
          <tr>
            <th scope="col">{{ t('thingsPage.property') }}</th>
            <th scope="col">{{ t('thingsPage.value') }}</th>
            <th scope="col">{{ t('thingsPage.newValue') }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(affordance, name) in thing.properties" :key="name" :data-property="name">
            <th scope="row">
              <code>{{ name }}</code>
              <span v-if="affordance.description" class="described">
                {{ affordance.description }}
              </span>
            </th>
            <td>
              <output :class="{ unread: property(name).unread !== undefined }">
                {{ affordance.writeOnly ? t('thingsPage.writeOnly') : shown(name) }}
              </output>
            </td>
            <td>
              <span v-if="affordance.readOnly" class="described">
                {{ t('thingsPage.readOnly') }}
              </span>
              <form v-else class="row" @submit.prevent="write(name)">
                <Field
                  :label="t('thingsPage.newValueOf', { name })"
                  :error="property(name).refusal"
                >
                  <TextField v-model="property(name).draft" />
                </Field>
                <Button :label="t('thingsPage.write')" type="submit" />
              </form>
            </td>
          </tr>
        </tbody>
      </table>

      <h3>{{ t('thingsPage.actions') }}</h3>
      <p v-if="Object.keys(thing.actions ?? {}).length === 0">
        {{ t('thingsPage.noActions') }}
      </p>
      <ul v-else class="actions">
        <li v-for="(affordance, name) in thing.actions" :key="name" :data-action="name">
          <h4>
            <code>{{ name }}</code>
          </h4>
          <p v-if="affordance.description" class="described">{{ affordance.description }}</p>
          <form class="row" @submit.prevent="run(name)">
            <Field :label="t('thingsPage.inputOf', { name })">
              <TextField v-model="action(name).input" />
            </Field>
            <Button :label="t('thingsPage.run')" kind="primary" type="submit" />
            <Button
              v-if="action(name).invocation !== undefined"
              :label="t('thingsPage.cancel')"
              @click="stop(name)"
            />
          </form>
          <output
            class="status"
            :class="action(name).status"
            :data-status="action(name).status"
            aria-live="polite"
          >
            {{ status(action(name)) }}
          </output>
        </li>
      </ul>
    </section>
  </main>
</template>

<style scoped>
.things {
  display: grid;
  gap: var(--space-4);
  max-width: 72rem;
  margin: 0 auto;
  padding: var(--space-6);
}

.thing,
.actions > li {
  display: grid;
  gap: var(--space-3);
}

.intro,
.described {
  color: var(--text-muted);
}

.described {
  display: block;
  font-size: var(--font-size-small);
  font-weight: normal;
}

.names {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-4);
  padding: 0;
  list-style: none;
}

.names [aria-current='page'] {
  font-weight: bold;
}

table {
  border-collapse: collapse;
  width: 100%;
  table-layout: fixed;
}

col.name {
  width: 22%;
}

col.value {
  width: 43%;
}

col.new {
  width: 35%;
}

th,
td {
  padding: var(--space-2);
  border-bottom: var(--hairline) solid var(--line-hairline);
  text-align: left;
  vertical-align: top;
}

output,
code {
  overflow-wrap: anywhere;
}

.row {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  align-items: end;
}

.actions {
  display: grid;
  gap: var(--space-4);
  padding: 0;
  list-style: none;
}

.unread,
.failed {
  color: var(--danger);
}

.connection {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.dot {
  inline-size: 0.625rem;
  block-size: 0.625rem;
  border-radius: 50%;
  background: var(--text-muted);
}

[data-state='online'] .dot {
  background: var(--success);
}

[data-state='lost'] .dot {
  background: var(--danger);
}

[data-state='mismatch'] .dot {
  background: var(--warning);
}
</style>
