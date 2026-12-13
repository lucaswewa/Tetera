<script setup lang="ts">
// The files brought into a project (P4.08c′): each with its upload's bytes, then its import's
// progress, to cancel; once ended, the dataset it became, or why it failed, at its file, to put
// away.
import { useI18n } from 'vue-i18n'
import Button from '../../ui/Button.vue'
import { bytes } from '../../ui/bytes'
import { useNotices } from '../../ui/notices'
import { hasEnded, useImports, type Import } from './imports'

defineProps<{ imports: readonly Import[] }>()
const { t } = useI18n()
const store = useImports()
const notices = useNotices()

const percent = (part: number) => Math.round(part * 100)
const cancel = (one: Import) => store.cancel(one).catch((e: unknown) => notices.refused(e))
</script>

<template>
  <section v-if="imports.length > 0" class="imports" :aria-label="t('imports.title')">
    <ul>
      <li v-for="one in imports" :key="one.key" :data-import="one.stage">
        <p class="head">
          <strong>{{ one.name }}</strong>
          <span class="muted">{{ t(`imports.stages.${one.stage}`) }}</span>
        </p>
        <p v-if="one.stage === 'uploading'" class="progress">
          <progress
            :value="one.sent"
            :max="Math.max(one.bytes, 1)"
            :aria-label="t('imports.uploading', { name: one.name })"
          />
          <span>{{ t('imports.sent', { sent: bytes(one.sent), of: bytes(one.bytes) }) }}</span>
        </p>
        <p v-else-if="one.stage === 'importing'" class="progress">
          <progress
            :value="one.job?.progress ?? 0"
            max="1"
            :aria-label="t('imports.importing', { name: one.name })"
          />
          <span>{{ t('imports.percent', { percent: percent(one.job?.progress ?? 0) }) }}</span>
        </p>
        <p v-if="one.stage === 'importing' && one.job?.message" class="muted">
          {{ one.job.message }}
        </p>
        <p v-if="one.stage === 'failed'" class="why" role="alert">
          {{ one.error || t('imports.lost') }}
        </p>
        <div class="actions">
          <a v-if="one.stage === 'imported' && one.dataset" :href="`#/gallery/${one.dataset}`">{{
            t('imports.open')
          }}</a>
          <Button
            v-if="!hasEnded(one)"
            kind="outlined"
            :label="one.cancelling ? t('imports.cancelling') : t('imports.cancel')"
            :aria-label="
              one.cancelling ? t('imports.cancelling') : t('imports.cancelName', { name: one.name })
            "
            :disabled="one.cancelling"
            @click="cancel(one)"
          />
          <Button
            v-else
            kind="bare"
            :label="t('imports.dismiss')"
            :aria-label="t('imports.dismissName', { name: one.name })"
            @click="store.dismiss(one)"
          />
        </div>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.imports ul {
  display: grid;
  gap: var(--space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: grid;
  gap: var(--space-1);
  padding: var(--space-2) var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-control);
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-2);
  overflow-wrap: anywhere;
}

.muted {
  color: var(--text-muted);
  font-size: var(--font-size-small);
  overflow-wrap: anywhere;
}

.why {
  color: var(--danger);
  font-size: var(--font-size-small);
  overflow-wrap: anywhere;
}

.progress {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--font-size-small);
}

progress {
  flex: 1;
  accent-color: var(--accent-fill);
}

.actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}
</style>
