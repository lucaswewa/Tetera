<script setup lang="ts">
// The About tab (P4.11c′): what Tetera is and runs on, from the `system` Thing. Its version, the
// commit it is built from and the commit's date, and how long the server has run; the platform,
// the compute, the memory and the disks; a link to the user's guide at the build's commit; and
// the licences of the server's crates and the app's packages, counted by licence and each listed
// on asking, with the notices they ask to be shown.
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { licences as readLicences, type Licences, type Package } from '../../api/about'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useProperty } from '../../api/live'
import { bytes } from '../../ui/bytes'
import { duration, stamp } from '../../ui/time'
import {
  byLicence,
  commitLink,
  EVERY,
  guideLink,
  shortCommit,
  sorted,
  type Build,
  type Compute,
  type Disk,
  type Memory,
  type Platform,
} from './about'

const { t } = useI18n()
const api = useApi()
const connection = useConnection()

const version = useProperty('system', 'version', EVERY)
const buildRead = useProperty('system', 'build', EVERY)
const uptimeRead = useProperty('system', 'uptime', EVERY)
const platformRead = useProperty('system', 'platform', EVERY)
const computeRead = useProperty('system', 'compute', EVERY)
const memoryRead = useProperty('system', 'memory', EVERY)
const disksRead = useProperty('system', 'disks', EVERY)

const build = computed(() => buildRead.state.value?.value as Build | undefined)
const platform = computed(() => platformRead.state.value?.value as Platform | undefined)
const compute = computed(() => computeRead.state.value?.value as Compute | undefined)
const memory = computed(() => memoryRead.state.value?.value as Memory | undefined)
const disks = computed(() => disksRead.state.value?.value as Disk[] | undefined)

// The uptime, counted on between its readings.
const now = ref(performance.now())
const ticking = setInterval(() => (now.value = performance.now()), 1_000)
onBeforeUnmount(() => clearInterval(ticking))
const readAt = shallowRef<{ seconds: number; at: number }>()
watch(
  () => uptimeRead.state.value?.value as number | undefined,
  (seconds) => {
    if (seconds !== undefined) readAt.value = { seconds, at: performance.now() }
  },
  { immediate: true },
)
const uptime = computed(() => {
  const read = readAt.value
  if (read === undefined) return undefined
  return duration(read.seconds + Math.max(0, now.value - read.at) / 1_000)
})

const commit = computed(() => build.value?.commit ?? undefined)
const committed = computed(() => {
  const at = build.value?.committed
  return at ? stamp(new Date(at)) : undefined
})
const linkToCommit = computed(() => commitLink(build.value))
const guide = computed(() => guideLink(build.value))

/** What a value is shown as while it is unread. */
const unknown = '—'

// The licences, read once, and again when the server is back if they couldn't be.
const licences = shallowRef<Licences>()
const unread = ref<string>()
let gone = false
async function read(): Promise<void> {
  unread.value = undefined
  try {
    const found = await readLicences(api)
    if (!gone) licences.value = found
  } catch (error) {
    if (!gone) unread.value = error instanceof Error ? error.message : String(error)
  }
}
void read()
onBeforeUnmount(() => (gone = true))
watch(
  () => connection.state.value === 'online',
  (online, was) => {
    if (online && was === false && licences.value === undefined) void read()
  },
)

/** Each list of licences: its key, heading's words, and packages. */
const lists = computed(() => {
  const found = licences.value
  if (found === undefined) return []
  return [
    { key: 'crates', title: t('about.crates', { n: found.crates.length }), packages: found.crates },
    {
      key: 'packages',
      title: t('about.packages', { n: found.packages.length }),
      packages: found.packages,
      unread: found.packagesUnread,
    },
  ] as { key: string; title: string; packages: Package[]; unread?: string }[]
})

const roleWord = (role: string) =>
  role === 'data' || role === 'scratch' ? t(`about.roles.${role}`) : role
</script>

<template>
  <section class="about">
    <h1>{{ t('tabs.about.title') }}</h1>
    <div class="parts">
      <section class="part" aria-labelledby="about-tetera" data-part="tetera">
        <h2 id="about-tetera">{{ t('about.tetera') }}</h2>
        <dl>
          <div data-fact="version">
            <dt>{{ t('about.version') }}</dt>
            <dd>{{ (version.state.value?.value as string | undefined) ?? unknown }}</dd>
          </div>
          <div data-fact="commit">
            <dt>{{ t('about.commit') }}</dt>
            <dd>
              <template v-if="commit">
                <a v-if="linkToCommit" :href="linkToCommit" target="_blank" rel="noreferrer">
                  <code>{{ shortCommit(commit) }}</code>
                </a>
                <code v-else>{{ shortCommit(commit) }}</code>
                <template v-if="committed"
                  >{{ ' ' }}{{ t('about.committed', { at: committed }) }}</template
                >
              </template>
              <template v-else-if="build">{{ t('about.noCommit') }}</template>
              <template v-else>{{ unknown }}</template>
            </dd>
          </div>
          <div data-fact="uptime">
            <dt>{{ t('about.uptime') }}</dt>
            <dd>{{ uptime ?? unknown }}</dd>
          </div>
        </dl>
        <p class="guide">
          <a v-if="guide" :href="guide" target="_blank" rel="noreferrer" data-guide>
            {{ t('about.guide') }}
          </a>
          <template v-else>{{ t('about.guideWhere') }}</template>
        </p>
      </section>

      <section class="part" aria-labelledby="about-platform" data-part="platform">
        <h2 id="about-platform">{{ t('about.platform') }}</h2>
        <dl v-if="platform">
          <div data-fact="distribution">
            <dt>{{ t('about.distribution') }}</dt>
            <dd>{{ platform.distribution ?? platform.os }}</dd>
          </div>
          <div data-fact="kernel">
            <dt>{{ t('about.kernel') }}</dt>
            <dd>{{ platform.kernel ?? unknown }}</dd>
          </div>
          <div data-fact="wsl">
            <dt>{{ t('about.wsl') }}</dt>
            <dd>{{ platform.wsl ?? t('about.notWsl') }}</dd>
          </div>
        </dl>
        <p v-else class="unknown">{{ unknown }}</p>
      </section>

      <section class="part" aria-labelledby="about-compute" data-part="compute">
        <h2 id="about-compute">{{ t('about.compute') }}</h2>
        <dl v-if="compute">
          <template v-if="compute.backend === 'cuda'">
            <div data-fact="gpu">
              <dt>{{ t('about.gpu') }}</dt>
              <dd>{{ compute.device ?? unknown }}</dd>
            </div>
            <div v-if="compute.memory" data-fact="gpu-memory">
              <dt>{{ t('about.gpuMemory') }}</dt>
              <dd>{{ bytes(compute.memory) }}</dd>
            </div>
            <div v-if="compute.compute_capability || compute.driver_cuda" data-fact="cuda">
              <dt>{{ t('about.cuda') }}</dt>
              <dd>
                {{
                  t('about.cudaIs', {
                    capability: compute.compute_capability ?? unknown,
                    driver: compute.driver_cuda ?? unknown,
                  })
                }}
              </dd>
            </div>
          </template>
          <div v-else data-fact="cpu">
            <dt>{{ t('about.cpu') }}</dt>
            <dd>{{ compute.reason ?? t('about.onCpu') }}</dd>
          </div>
          <div data-fact="sensor">
            <dt>{{ t('about.sensor') }}</dt>
            <dd>{{ t('about.pixels', { across: compute.sensor[0], down: compute.sensor[1] }) }}</dd>
          </div>
        </dl>
        <p v-else class="unknown">{{ unknown }}</p>
      </section>

      <section class="part" aria-labelledby="about-memory" data-part="memory">
        <h2 id="about-memory">{{ t('about.memory') }}</h2>
        <dl>
          <div data-fact="memory">
            <dt>{{ t('about.memoryIn') }}</dt>
            <dd>
              {{
                memory
                  ? t('about.available', { free: bytes(memory.available), of: bytes(memory.total) })
                  : unknown
              }}
            </dd>
          </div>
          <div v-for="disk in disks ?? []" :key="disk.role" :data-disk="disk.role">
            <dt>{{ roleWord(disk.role) }}</dt>
            <dd>
              {{ t('about.free', { free: bytes(disk.free), of: bytes(disk.total) }) }}
              <code class="path">{{ disk.path }}</code>
            </dd>
          </div>
        </dl>
      </section>
    </div>

    <section class="licences" aria-labelledby="about-licences" data-part="licences">
      <h2 id="about-licences">{{ t('about.licences') }}</h2>
      <p>{{ t('about.mit') }}</p>
      <p v-if="unread !== undefined" class="unread" role="alert">
        {{ t('about.unread', { why: unread }) }}
      </p>
      <p v-else-if="licences === undefined" class="unknown" role="status">
        {{ t('about.reading') }}
      </p>
      <section
        v-for="list in lists"
        :key="list.key"
        class="list"
        :aria-labelledby="`about-${list.key}`"
        :data-list="list.key"
      >
        <h3 :id="`about-${list.key}`">{{ list.title }}</h3>
        <p v-if="list.unread" class="unknown">{{ t('about.notListed', { why: list.unread }) }}</p>
        <ul class="counts" :aria-label="t('about.byLicence')">
          <li v-for="one in byLicence(list.packages)" :key="one.licence ?? ''">
            <span class="licence">{{ one.licence ?? t('about.noLicence') }}</span>
            {{ ' ' }}
            <span class="count">{{ one.count }}</span>
          </li>
        </ul>
        <details v-if="list.packages.length > 0">
          <summary>{{ t('about.each', { n: list.packages.length }) }}</summary>
          <table>
            <thead>
              <tr>
                <th scope="col">{{ t('about.name') }}</th>
                <th scope="col">{{ t('about.versionOf') }}</th>
                <th scope="col">{{ t('about.licence') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="one in sorted(list.packages)"
                :key="`${one.name}@${one.version}`"
                :data-package="one.name"
              >
                <td>{{ one.name }}</td>
                <td>{{ one.version }}</td>
                <td>{{ one.licence ?? t('about.noLicence') }}</td>
              </tr>
            </tbody>
          </table>
        </details>
      </section>
      <details v-if="licences" class="notices" data-notices>
        <summary>{{ t('about.notices') }}</summary>
        <pre>{{ licences.notices }}</pre>
      </details>
    </section>
  </section>
</template>

<style scoped>
.about {
  display: grid;
  gap: var(--space-6);
  padding: var(--space-6);
}

h1,
h2,
h3,
p {
  margin: 0;
}

h2 {
  font-size: var(--font-size-title);
}

h3 {
  font-size: var(--font-size-body);
  font-weight: var(--weight-semibold);
}

.parts {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(18rem, 1fr));
  gap: var(--space-4);
}

.part {
  display: grid;
  align-content: start;
  gap: var(--space-3);
  padding: var(--space-4);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

dl {
  display: grid;
  gap: var(--space-2);
  margin: 0;
}

dt {
  color: var(--text-muted);
}

dd {
  margin: 0;
  overflow-wrap: anywhere;
}

.path {
  display: block;
  color: var(--text-muted);
}

.unknown {
  color: var(--text-muted);
}

.unread {
  color: var(--danger);
}

.licences {
  display: grid;
  gap: var(--space-3);
  max-inline-size: 60rem;
}

.list {
  display: grid;
  gap: var(--space-2);
}

.counts {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.counts .count {
  margin-inline-start: var(--space-1);
  font-variant-numeric: tabular-nums;
  font-weight: var(--weight-semibold);
}

summary {
  cursor: pointer;
}

table {
  margin-block-start: var(--space-2);
  border-collapse: collapse;
}

th,
td {
  padding: var(--space-1) var(--space-4) var(--space-1) 0;
  text-align: start;
}

th {
  color: var(--text-muted);
  font-weight: var(--weight-regular);
}

pre {
  margin: var(--space-2) 0 0;
  white-space: pre-wrap;
  font: inherit;
}
</style>
