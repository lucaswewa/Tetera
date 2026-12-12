<script setup lang="ts">
// A scan being run (P4.07b): which tile it is at and how long the rest should take, with Pause,
// Resume and Cancel; and once it is over, what it made and how long it took, or why it stopped and
// what is kept of it. How it stands is a live region; the tile, changing several times a second,
// isn't.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import { useNotices } from '../../ui/notices'
import { duration } from '../../ui/time'
import { left, total, type Run } from './run'
import { useRuns, type Asked } from './runs'

const props = defineProps<{ run: Run }>()
const { t } = useI18n()
const runs = useRuns()
const notices = useNotices()

const n = computed(() => total(props.run))
const unit = computed(() => (props.run.plan?.pattern.kind === 'snake' ? 'tile' : 'plane'))

/** Whether it holds, or will: asked to, or told so and not asked to go on. */
const holds = computed(() => {
  const held = props.run.state === 'paused' || props.run.state === 'pausing'
  return runs.asked === 'pause' || (held && runs.asked !== 'resume')
})

/** How it stands. */
const said = computed(() => {
  const { state, taken, error, made } = props.run
  if (made !== undefined) {
    const { name, project } = made.dataset
    return t(
      `scan.run.done.${unit.value}`,
      { n: taken, time: duration(made.seconds), name, project },
      taken,
    )
  }
  if (state === 'failed')
    return t(`scan.run.failed.${unit.value}`, { at: taken + 1, n: n.value, why: error })
  if (state === 'cancelled') return t('scan.run.cancelled')
  if (runs.asked === 'cancel') return t('scan.run.cancelling')
  if (state === 'queued') return t('scan.run.queued')
  if (!holds.value) return t('scan.run.running')
  return t(state === 'paused' ? 'scan.run.paused' : 'scan.run.pausing')
})

/** The tile it is at, and the time left; what is kept, of one that was stopped. */
const about = computed(() => {
  const { state, taken, made } = props.run
  if (made !== undefined || state === 'queued' || n.value === 0) return undefined
  if (props.run.lost) return t('scan.run.lost')
  if (state === 'failed' || state === 'cancelled') {
    return t(`scan.run.kept.${unit.value}`, { taken, of: n.value }, taken)
  }
  const at = Math.min(taken + 1, n.value)
  return t(`scan.run.at.${unit.value}`, { at, n: n.value, left: duration(left(props.run)) })
})

async function ask(what: Asked): Promise<void> {
  try {
    await runs.ask(what)
  } catch (e) {
    notices.refused(e)
  }
}
</script>

<template>
  <section class="run" :aria-label="t('scan.run.label')" :data-run="run.state">
    <div>
      <p role="status">{{ said }}</p>
      <p v-if="about" class="about" data-about>{{ about }}</p>
      <progress
        v-if="runs.busy"
        :value="run.taken"
        :max="n || 1"
        :aria-label="t('scan.run.progress')"
      />
    </div>
    <div class="buttons">
      <template v-if="runs.busy">
        <!-- One button, so the focus stays on it; not there before there is a scan to hold. -->
        <Button
          v-if="run.state !== 'queued'"
          :kind="holds ? 'primary' : 'outlined'"
          :label="t(holds ? 'scan.run.resume' : 'scan.run.pause')"
          @click="ask(holds ? 'resume' : 'pause')"
        />
        <Button :label="t('scan.run.cancel')" @click="ask('cancel')" />
      </template>
      <template v-else>
        <a v-if="run.made" :href="`#/gallery/${run.made.dataset.id}`">{{ t('scan.run.open') }}</a>
        <Button :label="t('scan.run.clear')" @click="runs.clear()" />
      </template>
    </div>
  </section>
</template>

<style scoped>
.run {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3) var(--space-6);
  padding: var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
  font-variant-numeric: tabular-nums;
}

.run[data-run='failed'] {
  border-color: var(--danger);
}

p {
  margin: 0;
}

.about {
  color: var(--text-muted);
}

progress {
  inline-size: 100%;
  accent-color: var(--accent-fill);
}

.buttons {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
</style>
