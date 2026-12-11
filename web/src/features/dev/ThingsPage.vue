<script setup lang="ts">
// The developer's page of Things (P4.03a′, ADR-0039): the Things from their descriptions, and
// the one at `#/dev/things/<name>` at work through the client: its properties shown live, from
// its store (P4.03b′), a writable one written as JSON, and its actions run with an input in JSON,
// followed to their end, and cancelled while they run. What the server refuses is shown in its
// words, and a refused action raised as a notice too (P4.04b). Leaving the page cancels what it still follows, as any caller's abort does. Above them,
// the connection's state (P4.03b).
import { computed, onUnmounted, reactive, watch, watchEffect } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { cancel, follow } from '../../api/actions'
import { ApiError } from '../../api/errors'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useThings, type LiveThing, type PropertyState } from '../../api/live'
import { formFor, startAt } from '../../api/things'
import Button from '../../ui/Button.vue'
import Field from '../../ui/Field.vue'
import TextField from '../../ui/TextField.vue'
import { useNotices } from '../../ui/notices'

/** A property's new value as the page has it, and why it isn't JSON, if it isn't. */
interface Draft {
  text: string
  /** Whether it has been given the property's first value. */
  given: boolean
  notJson?: string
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
const store = useThings()
const connection = useConnection()
const notices = useNotices()
/** The connection's state in words, a mismatch with both versions. */
const connectionSaid = computed(() =>
  t(`thingsPage.connection.${connection.state.value}`, {
    server: connection.version.value ?? '',
    app: connection.wanted,
  }),
)
const things = computed(() => store.described)
const unread = computed(() =>
  store.unread === undefined ? '' : t('thingsPage.unread', { message: store.unread }),
)
const drafts = reactive<Record<string, Draft>>({})
const actions = reactive<Record<string, ActionState>>({})
const leaving = new AbortController()

const chosen = computed(() => {
  const name = route.params.thing
  return typeof name === 'string' && name !== '' ? name : undefined
})
const live = computed<LiveThing | undefined>(() =>
  chosen.value === undefined ? undefined : store.thing(chosen.value),
)
const thing = computed(() => live.value?.description)
const key = (name: string) => `${chosen.value ?? ''}/${name}`
// Each state is made when its Thing is chosen, before it is shown, and read through the
// reactive record, so that what changes it is seen.
const draft = (name: string) => drafts[key(name)] as Draft
const action = (name: string) => actions[key(name)] as ActionState
const property = (name: string) => live.value?.properties[name] as PropertyState

/** How to stop following the chosen Thing's properties. */
let leave: (() => void)[] = []
const unfollow = () => {
  for (const one of leave) one()
  leave = []
}
onUnmounted(() => {
  leaving.abort()
  unfollow()
})

/** The page's states of `chosen`'s properties and actions, made once, and its properties that
 * can be read followed while it is chosen. */
function prepare(chosenThing: LiveThing) {
  const described = chosenThing.description
  for (const name of Object.keys(described.properties ?? {})) {
    drafts[key(name)] ??= { text: '', given: false }
    if (chosenThing.readable(name)) leave.push(chosenThing.follow(name))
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

/** Reads each of the chosen Thing's properties followed again. */
async function readAll() {
  await live.value?.read()
}

/** Writes the property `name`'s new value: shown at once, and back if it is refused. */
async function write(name: string) {
  const chosenThing = live.value
  if (chosenThing === undefined) return
  const state = draft(name)
  const given = parsed(state.text, (said) => (state.notJson = said))
  if (given === undefined) return
  state.notJson = undefined
  await chosenThing.write(name, given.value)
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
    // A refusal is a notice too, in the server's words (P4.04b).
    if (!cancelled && !leaving.signal.aborted) notices.refused(e)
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

/** A property's value, as JSON; why it couldn't be read, if it never was. */
function shown(name: string): string {
  const state = property(name)
  if (state.known) return JSON.stringify(state.value) ?? 'null'
  if (state.unread !== undefined) return t('thingsPage.unreadValue', { message: state.unread })
  return t('thingsPage.reading')
}

/** Why a new value of `name` wasn't taken: not JSON, or refused by the server. */
const refusal = (name: string) => draft(name).notJson ?? property(name).refusal

void store.load().catch(() => undefined)
watch(
  live,
  (chosenThing) => {
    unfollow()
    if (chosenThing !== undefined) prepare(chosenThing)
  },
  { immediate: true },
)
// A writable property's new value starts from its first value.
watchEffect(() => {
  const chosenThing = live.value
  if (chosenThing === undefined) return
  for (const [name, state] of Object.entries(chosenThing.properties)) {
    const given = drafts[key(name)]
    if (given === undefined || given.given || !state.known) continue
    given.given = true
    if (given.text === '') given.text = JSON.stringify(state.value) ?? ''
  }
})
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
              <output
                :class="{
                  unread: !property(name).known && property(name).unread !== undefined,
                  stale: property(name).stale,
                }"
                :data-stale="property(name).stale || undefined"
              >
                {{ affordance.writeOnly ? t('thingsPage.writeOnly') : shown(name) }}
              </output>
              <span v-if="property(name).stale" class="stale">{{ t('thingsPage.stale') }}</span>
            </td>
            <td>
              <span v-if="affordance.readOnly" class="described">
                {{ t('thingsPage.readOnly') }}
              </span>
              <form v-else class="row" @submit.prevent="write(name)">
                <Field :label="t('thingsPage.newValueOf', { name })" :error="refusal(name)">
                  <TextField v-model="draft(name).text" />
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

/* A value the server hasn't confirmed for 5 s: muted, and marked in words. */
output.stale {
  color: var(--text-muted);
}

.stale:not(output) {
  margin-inline-start: var(--space-2);
  padding: 0 var(--space-1);
  border: var(--hairline) solid var(--warning);
  border-radius: var(--radius-control);
  color: var(--text-muted);
  font-size: var(--font-size-small);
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
