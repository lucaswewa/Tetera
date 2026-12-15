<script setup lang="ts">
// The Logging tab (P4.11c, OScope's W4.2): the server's log, the ring's records read with
// `search` on opening, then followed by the `record` event, in a list that draws only the rows in
// view. The filters, the least level, the target and text, apply to both, as the server's search
// does, and a change reads the log again. While the list is at its end it follows the tail;
// scrolled up, it holds, with the count of records since and *Follow*. A record heard after a gap
// in the numbers has the gap filled by `search(after_seq)`, from the last accounted for; so does
// one the ring holds that the tail hasn't brought a second later. A record's fields show on asking; the
// records listed are counted by level; and the log's files, when the server keeps them, are each
// to download.
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { act } from '../../api/actions'
import { useApi } from '../../api/client'
import { useConnection } from '../../api/connection'
import { useProperty, useThings } from '../../api/live'
import { logFilePath } from '../../api/media'
import Button from '../../ui/Button.vue'
import { bytes } from '../../ui/bytes'
import Field from '../../ui/Field.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import { clockTime, stamp } from '../../ui/time'
import VirtualList from '../../ui/VirtualList.vue'
import {
  Book,
  EVERY,
  EVERYTHING,
  GAP,
  LEVELS,
  leavesGap,
  matches,
  searchInput,
  type Counts,
  type Entry,
  type Filters,
  type Level,
  type LogFile,
  type Ring,
} from './log'

/** How long the filters settle after a key before the log is read again, ms. */
const SETTLE = 300
/** How long the tail has to bring a record the ring holds before it is asked for, ms. */
const LATE = 1_000
/** The level field's value for every level. */
const EVERY_LEVEL = 'every'

const { t } = useI18n()
const api = useApi()
const things = useThings()
const connection = useConnection()

/** The filters in force, and the fields that make them. */
const filters = ref<Filters>({ ...EVERYTHING })
const level = ref<string>(EVERY_LEVEL)
const target = ref('')
const text = ref('')
const levels = computed(() => [
  { value: EVERY_LEVEL, label: t('logging.everyLevel') },
  ...LEVELS.map((one) => ({ value: one, label: t(`logging.levels.${one}`) })),
])

/** The records kept, and what the page shows of them, made again after each change. */
const book = new Book()
const count = ref(0)
const counts = shallowRef<Counts>({ ...book.counts })
const version = ref(0)
const shown = () => {
  count.value = book.entries.length
  counts.value = { ...book.counts }
  version.value += 1
}
/** The record at `index`, as the list draws it. */
const entryAt = (index: number): Entry | undefined => {
  void version.value
  return book.entries[index]
}

/** Whether the list follows the tail; the records added since it stopped. */
const following = ref(true)
const unseen = ref(0)
watch(following, (now) => {
  if (now) unseen.value = 0
})
/** The record whose fields show. */
const chosen = ref<Entry>()

/** Whether the log is being read, and why it couldn't be. */
const reading = ref(false)
const unread = ref<string>()

/** The last record accounted for: kept, or known not to be asked for. Undefined while the log
 * is read, or when it couldn't be. */
let through: number | undefined
/** The newest record known to be made: heard in the tail, or held in the ring. */
let seen = 0
/** The records heard while the log is read, taken once it is. */
let early: Entry[] | undefined
/** Each reading of the log: an answer to an older one is dropped. */
let generation = 0

const said = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** Adds `found`, counting what is new if the list holds. */
function add(found: readonly Entry[]): void {
  const added = book.add(found)
  if (!following.value) unseen.value += added
  shown()
}

/** Reads the log as the filters ask: the ring's capacity and newest record, then every record
 * it holds that they ask for; then what the tail brought meanwhile. */
async function readAll(): Promise<void> {
  const mine = ++generation
  early = []
  through = undefined
  book.clear()
  // A new reading is listed from its end: none of it is new.
  following.value = true
  chosen.value = undefined
  shown()
  reading.value = true
  unread.value = undefined
  try {
    const ring: Ring = await api.read('/logs/ring')
    const found = await act(
      api,
      '/logs/search',
      searchInput(filters.value, { limit: ring.capacity }),
    )
    if (mine !== generation) return
    add(found)
    through = Math.max(ring.last_seq, book.last ?? 0)
    const waiting = early
    early = undefined
    for (const one of waiting) heard(one)
  } catch (error) {
    if (mine !== generation) return
    early = undefined
    unread.value = said(error)
  } finally {
    if (mine === generation) reading.value = false
  }
}

/** A record the tail brought: kept if the filters ask for it; a gap before it filled. */
function heard(entry: Entry): void {
  if (early !== undefined) {
    early.push(entry)
    return
  }
  seen = Math.max(seen, entry.seq)
  const gap = leavesGap(through, entry.seq)
  if (matches(filters.value, entry.record)) add([entry])
  if (gap) void fill()
  else if (through !== undefined) through = Math.max(through, entry.seq)
}

/** Whether a gap is being filled, and whether another was found meanwhile. */
let filling = false
let again = false

/** Fills the gap after the last record accounted for: `GAP` records at a time, after the last
 * of each, until one comes short, which reaches the tail. */
async function fill(): Promise<void> {
  if (filling) {
    again = true
    return
  }
  filling = true
  const mine = generation
  try {
    do {
      again = false
      let full = false
      do {
        if (through === undefined) return
        // Each record made before the search is asked is in its answer, if the filters ask.
        const known = seen
        const found = await act(
          api,
          '/logs/search',
          searchInput(filters.value, { limit: GAP, after_seq: through }),
        )
        if (mine !== generation) return
        add(found)
        full = found.length === GAP
        const last = found.at(-1)?.seq ?? 0
        through = full ? Math.max(through, last) : Math.max(through, last, known)
      } while (full)
    } while (again)
  } catch {
    // The next record heard, or the ring, finds the gap again.
  } finally {
    filling = false
  }
}

// The tail, once the Things are described; and the log read.
let leave: (() => void) | undefined
let gone = false
void things
  .load()
  .then(() => {
    if (gone) return
    leave = things.thing('logs')?.onEvent('record', ({ data }) => heard(data as Entry))
    void readAll()
  })
  .catch((error: unknown) => (unread.value = said(error)))
onBeforeUnmount(() => {
  gone = true
  leave?.()
})

// A record the ring holds that the tail hasn't brought a second later was missed.
const ringRead = useProperty('logs', 'ring', EVERY)
let late: ReturnType<typeof setTimeout> | undefined
watch(
  () => (ringRead.state.value?.value as Ring | undefined)?.last_seq,
  (newest) => {
    if (newest === undefined) return
    seen = Math.max(seen, newest)
    clearTimeout(late)
    late = setTimeout(() => {
      if (through !== undefined && newest > through) void fill()
    }, LATE)
  },
)
onBeforeUnmount(() => clearTimeout(late))

// The server back after it was lost: read again if the log couldn't be read.
watch(
  () => connection.state.value === 'online',
  (online) => {
    if (online && unread.value !== undefined) void readAll()
  },
)

// The filters, once they settle.
let settling: ReturnType<typeof setTimeout> | undefined
watch([level, target, text], () => {
  clearTimeout(settling)
  settling = setTimeout(() => {
    filters.value = {
      level: level.value === EVERY_LEVEL ? undefined : (level.value as Level),
      target: target.value,
      text: text.value,
    }
    void readAll()
  }, SETTLE)
})
onBeforeUnmount(() => clearTimeout(settling))

/** Follows the tail again, from its end. */
function follow(): void {
  following.value = true
}

const filesRead = useProperty('logs', 'files', EVERY)
const files = computed(() => filesRead.state.value?.value as LogFile[] | undefined)

const levelWord = (one: Level) => t(`logging.levels.${one}`)
const heading = 'logging-chosen'
</script>

<template>
  <section class="logging">
    <h1>{{ t('tabs.logging.title') }}</h1>
    <div class="filters">
      <Field data-field="level" :label="t('logging.level')">
        <Select v-model="level" :options="levels" />
      </Field>
      <Field data-field="target" :label="t('logging.target')" :hint="t('logging.targetHint')">
        <TextField v-model="target" />
      </Field>
      <Field data-field="text" :label="t('logging.text')" :hint="t('logging.textHint')">
        <TextField v-model="text" />
      </Field>
    </div>
    <ul class="counts" :aria-label="t('logging.counts')">
      <li v-for="one in LEVELS" :key="one" :data-level="one">
        <span class="name">{{ levelWord(one) }}</span>
        {{ ' ' }}
        <span class="count">{{ counts[one] }}</span>
      </li>
    </ul>
    <div class="body">
      <div class="records">
        <p v-if="unread !== undefined" class="unread" role="alert">
          {{ t('logging.unread', { why: unread }) }}
        </p>
        <p v-else-if="reading" class="waiting" role="status">{{ t('logging.reading') }}</p>
        <p v-else-if="count === 0" class="none">{{ t('logging.none') }}</p>
        <VirtualList
          v-model:follow="following"
          class="list"
          :count="count"
          :label="t('logging.records')"
        >
          <template #row="{ index }">
            <button
              v-if="entryAt(index)"
              type="button"
              class="record"
              :data-seq="entryAt(index)!.seq"
              :data-level="entryAt(index)!.record.level"
              :aria-pressed="chosen?.seq === entryAt(index)!.seq"
              @click="chosen = entryAt(index)"
            >
              <span class="time">{{ clockTime(entryAt(index)!.record.time) }}</span>
              <span class="level">{{ levelWord(entryAt(index)!.record.level) }}</span>
              <span class="target">{{ entryAt(index)!.record.target }}</span>
              <span class="message">{{ entryAt(index)!.record.message }}</span>
            </button>
          </template>
        </VirtualList>
        <div v-if="!following" class="held" data-held>
          <span role="status">{{ t('logging.unseen', { n: unseen }, unseen) }}</span>
          <Button kind="primary" :label="t('logging.follow')" @click="follow" />
        </div>
      </div>
      <aside v-if="chosen" class="chosen" :aria-labelledby="heading" data-chosen>
        <div class="chosen-title">
          <h2 :id="heading">{{ t('logging.record', { seq: chosen.seq }) }}</h2>
          <Button kind="bare" :label="t('logging.close')" @click="chosen = undefined" />
        </div>
        <dl>
          <div data-fact="time">
            <dt>{{ t('logging.time') }}</dt>
            <dd>{{ stamp(new Date(chosen.record.time)) }}</dd>
          </div>
          <div data-fact="level">
            <dt>{{ t('logging.level') }}</dt>
            <dd>{{ levelWord(chosen.record.level) }}</dd>
          </div>
          <div data-fact="target">
            <dt>{{ t('logging.target') }}</dt>
            <dd>{{ chosen.record.target }}</dd>
          </div>
          <div data-fact="message">
            <dt>{{ t('logging.message') }}</dt>
            <dd>{{ chosen.record.message }}</dd>
          </div>
          <div v-for="(value, name) in chosen.record.fields ?? {}" :key="name" :data-fact="name">
            <dt>{{ name }}</dt>
            <dd>{{ value }}</dd>
          </div>
        </dl>
      </aside>
    </div>
    <section class="files" aria-labelledby="logging-files">
      <h2 id="logging-files">{{ t('logging.files') }}</h2>
      <p v-if="files !== undefined && files.length === 0" class="none">
        {{ t('logging.noFiles') }}
      </p>
      <ul v-else-if="files !== undefined">
        <li v-for="file in files" :key="file.name" :data-file="file.name">
          <a :href="logFilePath(file.name)" :download="file.name">{{ file.name }}</a>
          <!-- A space, so the name and its size are read as two words. -->
          {{ ' ' }}
          <span class="about">
            {{
              t('logging.file', { bytes: bytes(file.bytes), at: stamp(new Date(file.modified)) })
            }}
          </span>
        </li>
      </ul>
    </section>
  </section>
</template>

<style scoped>
.logging {
  display: grid;
  grid-template-rows: auto auto auto minmax(0, 1fr) auto;
  gap: var(--space-3);
  box-sizing: border-box;
  block-size: 100%;
  padding: var(--space-6);
}

h1 {
  margin: 0;
}

h2 {
  margin: 0;
  font-size: var(--font-size-body);
  font-weight: var(--weight-semibold);
}

.filters {
  display: grid;
  grid-template-columns: 12rem repeat(2, minmax(10rem, 20rem));
  gap: var(--space-3);
  align-items: start;
}

.counts {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-4);
  margin: 0;
  padding: 0;
  list-style: none;
}

.counts .name {
  color: var(--text-muted);
}

.counts .count {
  margin-inline-start: var(--space-1);
  font-variant-numeric: tabular-nums;
  font-weight: var(--weight-semibold);
}

.body {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: var(--space-3);
  min-block-size: 0;
}

.records {
  position: relative;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  min-block-size: 0;
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

.list {
  grid-row: 2;
}

.record {
  display: grid;
  grid-template-columns: 5rem 4.5rem minmax(8rem, 16rem) minmax(0, 1fr);
  gap: var(--space-3);
  align-items: center;
  inline-size: 100%;
  padding: 0 var(--space-3);
  border: 0;
  background: none;
  color: var(--text);
  font: inherit;
  text-align: start;
  cursor: pointer;
}

.record:hover {
  background: var(--surface-hover);
}

.record[aria-pressed='true'] {
  background: var(--accent-tint);
}

.record:focus-visible {
  outline-offset: calc(-1 * var(--focus-width));
}

.record span {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.time,
.target {
  color: var(--text-muted);
  font-variant-numeric: tabular-nums;
}

.record[data-level='warn'] .level {
  color: var(--warning);
}

.record[data-level='error'] .level,
.record[data-level='critical'] .level {
  color: var(--danger);
  font-weight: var(--weight-semibold);
}

.held {
  position: absolute;
  inset-block-end: var(--space-3);
  inset-inline-end: var(--space-4);
  display: flex;
  gap: var(--space-3);
  align-items: center;
  padding: var(--space-2) var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
  background: var(--surface-raised);
}

.chosen {
  display: grid;
  align-content: start;
  gap: var(--space-3);
  inline-size: 22rem;
  overflow-y: auto;
  padding: var(--space-3);
  border: var(--hairline) solid var(--line-hairline);
  border-radius: var(--radius-raised);
}

.chosen-title {
  display: flex;
  gap: var(--space-3);
  align-items: center;
  justify-content: space-between;
}

.chosen dl {
  display: grid;
  gap: var(--space-2);
  margin: 0;
}

.chosen dt {
  color: var(--text-muted);
}

.chosen dd {
  margin: 0;
  overflow-wrap: anywhere;
}

.files ul {
  display: grid;
  gap: var(--space-1);
  margin: var(--space-2) 0 0;
  padding: 0;
  list-style: none;
}

.files .about {
  margin-inline-start: var(--space-2);
  color: var(--text-muted);
}

p {
  margin: 0;
}

.records > p {
  padding: var(--space-2) var(--space-3);
}

.none,
.waiting {
  color: var(--text-muted);
}

.unread {
  color: var(--danger);
}
</style>
