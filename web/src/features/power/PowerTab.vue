<script setup lang="ts">
// The Power tab (P4.11d, ADR-0024): restart the service or WSL, reboot or shut down the PC. Each
// action says what it does and the commands it runs; a press asks Power for it, and a dialog
// shows the commands, whether it is a dry run, and the seconds left to confirm, after which it
// can't be. The outcome shows under the action. A refusal shows there in the server's words:
// a hardware job queued or running refuses an action, naming the job, and *Force* asks past it.
// A dry run is asked here, or made by the server for every action. A restart that runs is
// expected, so the shell says *Restarting* while the server is away, and the app comes back by
// itself.
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useProperty } from '../../api/live'
import {
  askPower,
  confirmExpecting,
  GONE,
  RESTARTS,
  type PowerAction,
  type PowerActions,
  type PowerOutcome,
  type PowerRequest,
} from '../../api/power'
import AlertDialog from '../../ui/AlertDialog.vue'
import Button from '../../ui/Button.vue'
import Checkbox from '../../ui/Checkbox.vue'
import { EVERY, refusal, said, secondsLeft, type End } from './power'

const { t } = useI18n()
const api = useApi()
const connection = useConnection()

const read = useProperty('power', 'actions', EVERY)
const actions = computed(() => read.state.value?.value as PowerActions | undefined)
const unread = computed(() => read.state.value?.unread)
/** Whether the server makes every request a dry run. */
const serverDry = computed(() => actions.value?.dry_run === true)

/** A dry run asked of each action. */
const dryRun = ref(false)
/** The request the dialog asks to confirm, when it was answered, and whether it was forced. */
const asking = shallowRef<{ request: PowerRequest; at: number; forced: boolean }>()
const open = ref(false)
/** The action whose request or confirmation is on its way. */
const busy = ref<PowerAction>()
/** What each action last came to. */
const ends = shallowRef<Partial<Record<PowerAction, End>>>({})

const outcomeOf = (action: PowerAction): PowerOutcome | undefined => {
  const end = ends.value[action]
  return end !== undefined && 'outcome' in end ? end.outcome : undefined
}
const goneOf = (action: PowerAction) => {
  const end = ends.value[action]
  return end !== undefined && 'gone' in end
}
const refusedOf = (action: PowerAction) => {
  const end = ends.value[action]
  return end !== undefined && 'refused' in end ? end : undefined
}
const ended = (action: PowerAction, end: End | undefined) => {
  const others = { ...ends.value }
  delete others[action]
  ends.value = end === undefined ? others : { ...others, [action]: end }
}

// The seconds left, counted while the dialog is open.
const now = ref(0)
let ticking: ReturnType<typeof setInterval> | undefined
const stopTicking = () => clearInterval(ticking)
onBeforeUnmount(stopTicking)
/** The seconds left to confirm the request asked, by the time the server gives it. */
const left = computed(() => {
  const asked = asking.value
  const within = actions.value?.confirm_within_s
  return asked === undefined || within === undefined ? 0 : secondsLeft(asked.at, within, now.value)
})
watch(open, (isOpen) => {
  if (!isOpen) stopTicking()
})

/** Asks Power for `action`, forced if `force`, and opens the dialog to confirm it. */
async function ask(action: PowerAction, force = false): Promise<void> {
  busy.value = action
  ended(action, undefined)
  try {
    const request = await askPower(api, action, { dryRun: dryRun.value, force })
    const at = performance.now()
    asking.value = { request, at, forced: force }
    now.value = at
    stopTicking()
    ticking = setInterval(() => (now.value = performance.now()), 1_000)
    open.value = true
  } catch (error) {
    ended(action, refusal(error))
  } finally {
    busy.value = undefined
  }
}

/** Confirms the request the dialog showed. */
async function confirm(): Promise<void> {
  const asked = asking.value
  if (asked === undefined) return
  const action = asked.request.action
  busy.value = action
  try {
    const outcome = await confirmExpecting(api, asked.request, connection)
    ended(action, outcome === GONE ? { gone: true } : { outcome })
  } catch (error) {
    ended(action, refusal(error))
  } finally {
    busy.value = undefined
  }
}

/** The words for an outcome of `action`. */
function done(action: PowerAction, outcome: PowerOutcome): string {
  if (outcome.dry_run) return t('power.done.dryRun')
  return RESTARTS.includes(action) ? t('power.done.restarting') : t('power.done.ran')
}

const shuts = (action: PowerAction) => action === 'reboot' || action === 'shutdown'
</script>

<template>
  <section class="power">
    <h1>{{ t('tabs.power.title') }}</h1>
    <p class="about">{{ t('power.about') }}</p>
    <p v-if="serverDry" class="dry-server" data-dry-server>{{ t('power.serverDry') }}</p>
    <label v-else class="dry-run-choice">
      <Checkbox v-model="dryRun" />
      <span>{{ t('power.dryRun') }}</span>
    </label>
    <p v-if="actions === undefined" class="unknown" role="status">
      {{ unread === undefined ? t('power.reading') : t('power.unread', { why: unread }) }}
    </p>
    <ul v-else class="actions">
      <li
        v-for="one in actions.actions"
        :key="one.action"
        class="action"
        :data-action="one.action"
        :aria-labelledby="`power-${one.action}`"
      >
        <h2 :id="`power-${one.action}`">{{ t(`power.actions.${one.action}.name`) }}</h2>
        <p>{{ one.what }}</p>
        <p class="runs">{{ t('power.runs') }}</p>
        <ul class="commands">
          <li v-for="command in one.commands" :key="command">
            <code>{{ command }}</code>
          </li>
        </ul>
        <div>
          <Button
            :label="t(`power.actions.${one.action}.ask`)"
            icon="power"
            :kind="shuts(one.action) ? 'danger' : 'primary'"
            :disabled="busy !== undefined"
            @click="ask(one.action)"
          />
        </div>
        <div v-if="outcomeOf(one.action)" class="outcome" role="status" data-outcome>
          <p>{{ done(one.action, outcomeOf(one.action)!) }}</p>
          <pre v-for="(line, at) in said(outcomeOf(one.action)!)" :key="at">{{ line }}</pre>
        </div>
        <div v-else-if="goneOf(one.action)" class="outcome" role="status" data-outcome>
          <p>{{ t('power.done.gone') }}</p>
        </div>
        <div v-if="refusedOf(one.action)" class="refused" role="alert" data-refused>
          <p>{{ refusedOf(one.action)!.refused }}</p>
          <div v-if="refusedOf(one.action)!.forJob">
            <Button
              :label="t('power.force')"
              kind="danger"
              :disabled="busy !== undefined"
              @click="ask(one.action, true)"
            />
          </div>
        </div>
      </li>
    </ul>
    <AlertDialog
      v-model:open="open"
      :title="asking ? t(`power.actions.${asking.request.action}.confirmTitle`) : ''"
      :description="t('power.dialog.about')"
      :confirm="asking ? t(`power.actions.${asking.request.action}.confirm`) : ''"
      :disabled="left === 0"
      danger
      @confirm="confirm"
    >
      <p v-if="asking?.request.dry_run" class="dry-run" data-dry-run>
        {{ t('power.dialog.dryRun') }}
      </p>
      <p v-if="asking?.forced" class="forced" data-forced>{{ t('power.dialog.forced') }}</p>
      <p>{{ t('power.dialog.runs') }}</p>
      <ul class="commands">
        <li v-for="command in asking?.request.commands ?? []" :key="command">
          <code>{{ command }}</code>
        </li>
      </ul>
      <p class="left" data-left>
        {{ left > 0 ? t('power.dialog.left', { n: left }, left) : t('power.dialog.expired') }}
      </p>
    </AlertDialog>
  </section>
</template>

<style scoped>
.power {
  display: grid;
  align-content: start;
  gap: var(--space-4);
  max-inline-size: 60rem;
  padding: var(--space-6);
}

h1,
h2,
p {
  margin: 0;
}

h2 {
  font-size: var(--font-size-title);
}

.about,
.runs,
.unknown {
  color: var(--text-muted);
}

.dry-run-choice {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.dry-server,
.dry-run,
.forced {
  color: var(--warning);
  font-weight: var(--weight-semibold);
}

.actions {
  display: grid;
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.action {
  display: grid;
  gap: var(--space-2);
  padding: var(--space-4);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

.commands {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding-inline-start: var(--space-6);
}

code {
  overflow-wrap: anywhere;
}

.outcome,
.refused {
  display: grid;
  gap: var(--space-2);
}

.refused > p {
  color: var(--danger);
}

pre {
  margin: 0;
  white-space: pre-wrap;
  font: inherit;
  color: var(--text-muted);
}

.left {
  font-variant-numeric: tabular-nums;
}
</style>
