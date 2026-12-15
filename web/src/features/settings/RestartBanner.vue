<script setup lang="ts">
// The restart a change waits for (P4.11a): shown while any does, each change with its reason in
// the server's words; and *Restart Tetera…*, asked of Power, then confirmed in a dialog that says
// what would run, and whether it is a dry run, before anything does (ADR-0024). Cancelled, the
// request lapses unconfirmed. A refusal, of the request or of its confirmation, shows below the
// button in the server's words; a confirmation is told as a notice, and a restart that runs is
// expected, so the shell says *Restarting* while the server is away (P4.11d).
import { ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { askPower, confirmExpecting, GONE, type PowerRequest } from '../../api/power'
import AlertDialog from '../../ui/AlertDialog.vue'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import { said, type RestartReason } from './settings'

defineProps<{ reasons: readonly RestartReason[] }>()

const { t } = useI18n()
const api = useApi()
const connection = useConnection()
const notices = useNotices()
/** The request waiting for its confirmation, while the dialog asks. */
const request = ref<PowerRequest>()
const open = ref(false)
const busy = ref(false)
const refused = ref<string>()
const heading = useId()

/** Asks Power for the restart, and opens the dialog to confirm it. */
async function ask(): Promise<void> {
  busy.value = true
  refused.value = undefined
  try {
    request.value = await askPower(api, 'restart_service')
    open.value = true
  } catch (error) {
    refused.value = said(error)
  } finally {
    busy.value = false
  }
}

/** Confirms the request the dialog showed. */
async function confirm(): Promise<void> {
  const asked = request.value
  if (asked === undefined) return
  busy.value = true
  try {
    // The server may stop before it answers, as it restarts: the restart under way.
    const outcome = await confirmExpecting(api, asked, connection)
    const dry = outcome !== GONE && outcome.dry_run
    notices.raise('info', t(dry ? 'settings.restart.dryRunDone' : 'settings.restart.done'))
  } catch (error) {
    refused.value = said(error)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section
    v-if="reasons.length > 0"
    class="restart"
    :aria-labelledby="heading"
    data-panel="restart"
  >
    <h2 :id="heading">{{ t('settings.restart.needed') }}</h2>
    <ul class="reasons">
      <li v-for="reason in reasons" :key="`${reason.what} ${reason.extension ?? ''}`">
        {{ reason.why }}
      </li>
    </ul>
    <div>
      <Button
        :label="t('settings.restart.button')"
        icon="power"
        kind="primary"
        :disabled="busy"
        @click="ask"
      />
    </div>
    <p v-if="refused !== undefined" class="refused" role="alert">{{ refused }}</p>
    <AlertDialog
      v-model:open="open"
      :title="t('settings.restart.title')"
      :description="t('settings.restart.description')"
      :confirm="t('settings.restart.confirm')"
      danger
      @confirm="confirm"
    >
      <p v-if="request?.dry_run" class="dry-run">{{ t('settings.restart.dryRun') }}</p>
      <p>{{ t('settings.restart.runs') }}</p>
      <ul class="commands">
        <li v-for="command in request?.commands ?? []" :key="command">
          <code>{{ command }}</code>
        </li>
      </ul>
    </AlertDialog>
  </section>
</template>

<style scoped>
.restart {
  display: grid;
  gap: var(--space-3);
  padding: var(--space-4);
  border: var(--hairline) solid var(--warning);
  border-radius: var(--radius-control);
  background: var(--surface-raised);
}

h2 {
  font-size: var(--font-size-title);
}

.reasons,
.commands {
  display: grid;
  gap: var(--space-1);
  margin: 0;
  padding-inline-start: var(--space-6);
}

.refused {
  margin: 0;
  color: var(--danger);
}

.dry-run {
  color: var(--warning);
}

code {
  overflow-wrap: anywhere;
}
</style>
