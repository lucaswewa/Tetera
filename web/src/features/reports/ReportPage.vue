<script setup lang="ts">
// A report made (P4.10d⁗), at its own address, `#/report/<dataset>/<report>`, the Workspace's: its
// name over it, read from the dataset's artifacts; the report's page in a frame, as the server
// serves it, which runs nothing and fetches nothing (P4.10d); *Print*, the browser's, to paper or
// to PDF, through the frame's own window, which its policy allows; and its HTML to download, the
// file the dataset keeps. A report that isn't the dataset's, or isn't there, is said to be so.
import { computed, ref, shallowRef, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { reportPath } from '../../api/media'
import Button from '../../ui/Button.vue'

const { t } = useI18n()
const route = useRoute()
const api = useApi()
const frame = useTemplateRef('frame')

const dataset = computed(() => String(route.params.dataset ?? ''))
const artifact = computed(() => String(route.params.artifact ?? ''))

/** The report as the dataset lists it: its name, and its page's file to download. */
const report = shallowRef<{ name: string; html: string | undefined }>()
/** Why it couldn't be read, if it couldn't. */
const unread = ref<string>()
/** Whether the frame has its page, which can then be printed. */
const loaded = ref(false)

let asked = 0
async function read(): Promise<void> {
  const mine = ++asked
  report.value = undefined
  unread.value = undefined
  loaded.value = false
  try {
    const all = await act(api, '/datasets/artifacts', { id: dataset.value })
    if (mine !== asked) return
    const found = all.find(({ info }) => info.id === artifact.value && info.kind === 'report')
    if (found === undefined) unread.value = t('report.missing')
    else
      report.value = {
        name: found.info.name,
        html: found.downloads.find((path) => path.endsWith('/report.html')),
      }
  } catch (e) {
    if (mine === asked) unread.value = e instanceof Error ? e.message : String(e)
  }
}
watch([dataset, artifact], () => void read(), { immediate: true })

function print(): void {
  frame.value?.contentWindow?.print()
}
</script>

<template>
  <div class="report-page">
    <header>
      <p class="elsewhere">
        <RouterLink :to="{ name: 'reports' }">{{ t('report.toReports') }}</RouterLink>
      </p>
      <h1 id="report-heading">{{ report?.name ?? t('report.untitled') }}</h1>
      <div v-if="report" class="actions">
        <Button icon="print" :label="t('report.print')" :disabled="!loaded" @click="print" />
        <a v-if="report.html" :href="report.html" download="report.html" data-download>{{
          t('report.download')
        }}</a>
      </div>
    </header>
    <p v-if="unread !== undefined" class="unread" role="alert">
      {{ t('report.unread', { why: unread }) }}
    </p>
    <p v-else-if="report === undefined" class="waiting" role="status">{{ t('report.reading') }}</p>
    <iframe
      v-else
      ref="frame"
      :key="artifact"
      :src="reportPath(artifact)"
      :title="report.name"
      sandbox="allow-same-origin allow-modals"
      data-report
      @load="loaded = true"
    />
  </div>
</template>

<style scoped>
.report-page {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  block-size: 100%;
  padding: var(--space-4);
}

header {
  display: grid;
  gap: var(--space-2);
}

h1,
.elsewhere {
  margin: 0;
}

h1 {
  overflow-wrap: anywhere;
}

.actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-3);
}

iframe {
  flex: 1;
  min-block-size: 30rem;
  inline-size: 100%;
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

.waiting {
  color: var(--text-muted);
}

.unread {
  color: var(--danger);
}
</style>
