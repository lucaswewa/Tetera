<script setup lang="ts">
// The reports made while the app is open, in the reports page's pane (P4.10d⁗), the newest first:
// each template on its dataset, how its job stands, *Cancel* while it is queued or running, and
// once made, a link to the report at its own address; or why it failed.
import { reactive } from 'vue'
import { useI18n } from 'vue-i18n'
import IconButton from '../../ui/IconButton.vue'
import { isOn, reportOf, useMade, type Made } from './made'

const { t } = useI18n()
const made = useMade()
/** Why the last cancel was refused, by the job's id. */
const refused = reactive(new Map<string, string>())

/** How `one` stands, in words. */
function standing({ job }: Made): string {
  if (job.state === 'running' && job.cancel_requested) return t('reports.made.cancelling')
  if (job.state === 'running')
    return t('reports.made.running', { percent: Math.round(job.progress * 100) })
  if (job.state === 'failed') return t('reports.made.failed', { why: job.error ?? '' })
  return t(`reports.made.${job.state}`)
}

async function cancel(one: Made): Promise<void> {
  refused.delete(one.job.id)
  try {
    await made.cancel(one)
  } catch (e) {
    refused.set(one.job.id, e instanceof Error ? e.message : String(e))
  }
}
</script>

<template>
  <section v-if="made.all.length > 0" class="made" :aria-label="t('reports.made.title')">
    <h2>{{ t('reports.made.title') }}</h2>
    <ul>
      <li
        v-for="one in made.all"
        :key="one.job.id"
        :data-made="one.job.id"
        :data-state="one.job.state"
      >
        <div class="head">
          <span class="what">{{
            t('reports.made.on', { template: one.template, dataset: one.dataset.name })
          }}</span>
          <IconButton
            v-if="isOn(one.job)"
            icon="stop"
            :label="t('reports.made.cancel', { template: one.template, dataset: one.dataset.name })"
            :disabled="one.job.cancel_requested"
            @click="cancel(one)"
          />
        </div>
        <span class="standing" :role="isOn(one.job) ? undefined : 'status'">{{
          standing(one)
        }}</span>
        <RouterLink
          v-if="reportOf(one.job) !== undefined"
          :to="{
            name: 'report',
            params: { dataset: one.dataset.id, artifact: reportOf(one.job) },
          }"
        >
          {{ t('reports.made.see') }}
        </RouterLink>
        <p v-if="refused.has(one.job.id)" class="refused">{{ refused.get(one.job.id) }}</p>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.made {
  display: grid;
  gap: var(--space-2);
}

h2 {
  margin: 0;
}

ul {
  display: grid;
  gap: var(--space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  gap: 2px;
}

.head {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

.what {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}

.standing {
  color: var(--text-muted);
  font-size: var(--font-size-small);
}

li[data-state='failed'] .standing,
.refused {
  color: var(--danger);
}

.refused {
  margin: 0;
  font-size: var(--font-size-small);
}
</style>
