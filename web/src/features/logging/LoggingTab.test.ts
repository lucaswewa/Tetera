// The Logging tab (P4.11c) over a server by hand: the ring's records read on opening, as the
// filters ask, then the tail followed; held when scrolled up, with the records since counted,
// and followed again; a gap filled, a thousand records at a time, whether a record heard or the
// ring finds it; the filters read again once they settle, and applied to the tail; an answer to
// an older reading let go; a record's fields on asking; the log's files; the tail let go.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { entry, logsWorld } from '../../../test/logs'
import Button from '../../ui/Button.vue'
import Select from '../../ui/Select.vue'
import TextField from '../../ui/TextField.vue'
import VirtualList from '../../ui/VirtualList.vue'
import { GAP } from './log'
import LoggingTab from './LoggingTab.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        tabs: { logging: { title: 'Logging' } },
        logging: {
          everyLevel: 'every',
          levels: {
            trace: 'T',
            debug: 'D',
            info: 'I',
            warn: 'W',
            error: 'E',
            critical: 'C',
          },
          unread: 'unread: {why}',
          reading: 'reading',
          none: 'none',
          unseen: 'none new | one new | {n} new',
          follow: 'follow',
          record: 'record {seq}',
          close: 'close',
          noFiles: 'no files',
          file: '{bytes} at {at}',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

// Happy DOM lays nothing out: the list's box is given a height, so every row of a test is drawn.
beforeAll(() =>
  Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
    configurable: true,
    get(this: HTMLElement) {
      return this.classList.contains('virtual') ? 100_000 : 0
    },
  }),
)
afterAll(() => Reflect.deleteProperty(HTMLElement.prototype, 'clientHeight'))
beforeEach(
  () =>
    void vi.useFakeTimers({
      toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'],
    }),
)
afterEach(() => void vi.useRealTimers())

const mounted: { unmount(): void }[] = []
afterEach(() => mounted.splice(0).forEach((one) => one.unmount()))

/** The ring holding records 1 to `n`. */
const holding = (n: number, world = logsWorld()) => {
  for (let seq = 1; seq <= n; seq += 1) world.world.ring.push(entry(seq))
  return world
}

/** The tab over `world`, its socket open and the log read. */
async function tab(world = holding(3)) {
  const shown = mount(LoggingTab, {
    global: { plugins: [strings(), createPinia()], provide: world.provide },
    attachTo: document.body,
  })
  mounted.push(shown)
  await flushPromises()
  world.fake.last('logs').open()
  await flushPromises()
  const list = () => shown.getComponent(VirtualList)
  return {
    ...world,
    shown,
    list,
    /** The records listed, by number. */
    seqs: () => shown.findAll('[data-seq]').map((one) => Number(one.attributes('data-seq'))),
    /** The count of each level, as the tab says it. */
    counts: () =>
      Object.fromEntries(
        shown
          .findAll('.counts li')
          .map((one) => [one.attributes('data-level'), Number(one.get('.count').text())]),
      ),
    /** What the held list says, if it holds. */
    held: () => shown.find('[data-held]'),
    /** The record `one` made, then the page settled. */
    async made(...ones: Parameters<typeof world.make>) {
      world.make(...ones)
      await flushPromises()
    },
  }
}

describe('opening', () => {
  it("reads the ring's records, as many as it holds, and lists them in order, counted by level", async () => {
    const world = logsWorld()
    world.world.capacity = 50
    world.world.ring.push(
      entry(1, 'a', 'info'),
      entry(2, 'b', 'warn'),
      entry(3, 'c', 'error', 'tetera_api'),
    )
    const at = await tab(world)
    expect(at.calls.filter((one) => one.includes('/logs/'))[0]).toBe('GET /logs/ring')
    expect(at.searches()).toEqual([{ limit: 50 }])
    expect(at.seqs()).toEqual([1, 2, 3])
    expect(at.list().props('count')).toBe(3)
    expect(at.counts()).toEqual({ trace: 0, debug: 0, info: 1, warn: 1, error: 1, critical: 0 })
    const third = at.shown.get('[data-seq="3"]')
    expect(third.attributes('data-level')).toBe('error')
    expect(third.get('.level').text()).toBe('E')
    expect(third.get('.target').text()).toBe('tetera_api')
    expect(third.get('.message').text()).toBe('c')
    expect(at.shown.find('[role="alert"]').exists()).toBe(false)
    expect(at.shown.find('.records .none').exists()).toBe(false)
  })

  it('says when no record is listed', async () => {
    const at = await tab(logsWorld())
    expect(at.seqs()).toEqual([])
    expect(at.shown.get('.records .none').text()).toBe('none')
  })

  it('takes what the tail brought while the log was read, after it, once', async () => {
    const world = holding(3)
    let answer = () => undefined as void
    world.world.searchAfter = new Promise((done) => (answer = done))
    const at = await tab(world)
    expect(at.shown.get('.records [role="status"]').text()).toBe('reading')
    // Made after the search was answered, though before the answer came.
    world.tell(entry(3))
    await at.made(entry(4))
    world.tell(entry(4))
    await flushPromises()
    expect(at.seqs()).toEqual([])
    answer()
    await flushPromises()
    expect(at.seqs()).toEqual([1, 2, 3, 4])
    expect(at.searches()).toHaveLength(1)
    expect(at.shown.find('.records [role="status"]').exists()).toBe(false)
  })

  it('accounts for the records the search found past the newest the ring said', async () => {
    const world = holding(3)
    world.world.lastSeq = 2
    const at = await tab(world)
    expect(at.seqs()).toEqual([1, 2, 3])
    await at.made(entry(4))
    expect(at.searches()).toHaveLength(1)
    expect(at.seqs()).toEqual([1, 2, 3, 4])
  })

  it("says why the log can't be read, and reads it again when the server is back", async () => {
    const world = holding(2)
    world.world.refusing = 'the ring is busy'
    const at = await tab(world)
    expect(at.shown.get('[role="alert"]').text()).toBe('unread: the ring is busy')
    expect(at.seqs()).toEqual([])
    at.state.value = 'lost'
    await flushPromises()
    at.state.value = 'online'
    await flushPromises()
    expect(at.shown.find('[role="alert"]').exists()).toBe(false)
    expect(at.seqs()).toEqual([1, 2])
    // Back again, read well: not read again.
    at.state.value = 'lost'
    await flushPromises()
    at.state.value = 'online'
    await flushPromises()
    expect(at.searches()).toHaveLength(2)
  })
})

describe('the tail', () => {
  it('lists each record heard, following it to the end', async () => {
    const at = await tab()
    expect(at.list().props('follow')).toBe(true)
    await at.made(entry(4, 'd', 'warn'))
    await at.made(entry(5))
    expect(at.seqs()).toEqual([1, 2, 3, 4, 5])
    expect(at.counts().warn).toBe(1)
    expect(at.held().exists()).toBe(false)
    expect(at.searches()).toHaveLength(1)
  })

  it('holds when scrolled up, counting the records since, and follows again on asking', async () => {
    const at = await tab()
    at.list().vm.$emit('update:follow', false)
    await flushPromises()
    expect(at.list().props('follow')).toBe(false)
    expect(at.held().get('[role="status"]').text()).toBe('none new')
    await at.made(entry(4))
    expect(at.held().get('[role="status"]').text()).toBe('one new')
    await at.made(entry(5))
    await at.made(entry(5))
    expect(at.held().get('[role="status"]').text()).toBe('2 new')
    expect(at.seqs()).toEqual([1, 2, 3, 4, 5])
    await at.held().getComponent(Button).trigger('click')
    expect(at.list().props('follow')).toBe(true)
    expect(at.held().exists()).toBe(false)
    // Scrolled up again: counted from none.
    at.list().vm.$emit('update:follow', false)
    await flushPromises()
    expect(at.held().get('[role="status"]').text()).toBe('none new')
    // Scrolled back to the end: following.
    at.list().vm.$emit('update:follow', true)
    await flushPromises()
    expect(at.held().exists()).toBe(false)
  })
})

describe('a gap', () => {
  it('is filled: the records missed asked for after the last accounted for', async () => {
    const at = await tab()
    await at.made(entry(4), true)
    await at.made(entry(5), true)
    await at.made(entry(6))
    expect(at.searches()).toEqual([{ limit: 10_000 }, { limit: GAP, after_seq: 3 }])
    expect(at.seqs()).toEqual([1, 2, 3, 4, 5, 6])
    // Accounted for through the newest: the next asks for nothing.
    await at.made(entry(7))
    expect(at.searches()).toHaveLength(2)
    expect(at.seqs()).toEqual([1, 2, 3, 4, 5, 6, 7])
  })

  it('is filled a thousand records at a time, after the last of each, until one comes short', async () => {
    const at = await tab()
    for (let seq = 4; seq <= 2_503; seq += 1) at.make(entry(seq), true)
    await at.made(entry(2_504))
    expect(at.searches().map((one) => one.after_seq)).toEqual([undefined, 3, 1_003, 2_003])
    expect(at.list().props('count')).toBe(2_504)
    expect(at.counts().info).toBe(2_504)
  })

  it('found again while it is filled, is filled after', async () => {
    const at = await tab()
    let answer = () => undefined as void
    at.world.searchAfter = new Promise((done) => (answer = done))
    await at.made(entry(4), true)
    await at.made(entry(5))
    await at.made(entry(6), true)
    await at.made(entry(7))
    expect(at.searches()).toHaveLength(2)
    answer()
    await flushPromises()
    expect(at.seqs()).toEqual([1, 2, 3, 4, 5, 6, 7])
    // The first answered with those made by then; the second asks after them.
    expect(at.searches().map((one) => one.after_seq)).toEqual([undefined, 3, 5])
  })

  it('that the ring shows and the tail never brings, is filled a second later', async () => {
    const at = await tab()
    at.make(entry(4), true)
    await vi.advanceTimersByTimeAsync(5_000)
    expect(at.searches()).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(1_000)
    expect(at.searches().at(-1)).toEqual({ limit: GAP, after_seq: 3 })
    expect(at.seqs()).toEqual([1, 2, 3, 4])
    // Shown by the ring before the tail brings it, within the second: not asked for.
    at.make(entry(5), true)
    const reads = () => at.calls.filter((one) => one === 'GET /logs/ring').length
    const before = reads()
    while (reads() === before) await vi.advanceTimersByTimeAsync(100)
    await vi.advanceTimersByTimeAsync(10)
    at.tell(entry(5))
    await vi.advanceTimersByTimeAsync(6_000)
    expect(at.searches()).toHaveLength(2)
    expect(at.seqs()).toEqual([1, 2, 3, 4, 5])
  })

  it('filled for an older reading, is let go', async () => {
    const at = await tab()
    let answer = () => undefined as void
    at.world.searchAfter = new Promise((done) => (answer = done))
    await at.made(entry(4), true)
    await at.made(entry(5))
    expect(at.searches().at(-1)).toEqual({ limit: GAP, after_seq: 3 })
    at.world.searchAfter = undefined
    await at.shown.findAllComponents(TextField)[1]!.vm.$emit('update:modelValue', 'nothing')
    await vi.advanceTimersByTimeAsync(300)
    expect(at.seqs()).toEqual([])
    answer()
    await flushPromises()
    expect(at.seqs()).toEqual([])
  })

  it("isn't filled again once a filtered search comes back short", async () => {
    const at = await tab()
    await at.shown.getComponent(Select).vm.$emit('update:modelValue', 'error')
    await vi.advanceTimersByTimeAsync(300)
    expect(at.searches().at(-1)).toEqual({ level: 'error', limit: 10_000 })
    at.make(entry(4), true)
    await vi.advanceTimersByTimeAsync(6_000)
    expect(at.searches().at(-1)).toEqual({ level: 'error', limit: GAP, after_seq: 3 })
    expect(at.searches()).toHaveLength(3)
    await vi.advanceTimersByTimeAsync(20_000)
    expect(at.searches()).toHaveLength(3)
    // Accounted for through the newest the ring said: the next, let go, leaves no gap.
    await at.made(entry(5))
    expect(at.searches()).toHaveLength(3)
    expect(at.seqs()).toEqual([])
  })
})

describe('the filters', () => {
  it('read the log again once they settle, and keep from the tail only what they ask for', async () => {
    const at = await tab()
    at.world.ring.push(
      entry(4, 'slow', 'warn', 'tetera_api::scan'),
      entry(5, 'slow too', 'error', 'tetera_jobs'),
    )
    await at.shown.getComponent(Select).vm.$emit('update:modelValue', 'warn')
    const [target, text] = at.shown.findAllComponents(TextField)
    await target!.vm.$emit('update:modelValue', 'tetera_api')
    await vi.advanceTimersByTimeAsync(200)
    await text!.vm.$emit('update:modelValue', 'SLOW')
    await vi.advanceTimersByTimeAsync(299)
    expect(at.searches()).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(at.searches().at(-1)).toEqual({
      level: 'warn',
      target: 'tetera_api',
      text: 'SLOW',
      limit: 10_000,
    })
    expect(at.seqs()).toEqual([4])
    expect(at.counts()).toEqual({ trace: 0, debug: 0, info: 0, warn: 1, error: 0, critical: 0 })
    await at.made(entry(6, 'slow', 'info'))
    await at.made(entry(7, 'quick', 'error'))
    await at.made(entry(8, 'slow', 'error', 'tetera_api::stage'))
    expect(at.seqs()).toEqual([4, 8])
    // Those let go were accounted for: no gap.
    expect(at.searches()).toHaveLength(2)
    // Every level again.
    await at.shown.getComponent(Select).vm.$emit('update:modelValue', 'every')
    await vi.advanceTimersByTimeAsync(300)
    expect(at.searches().at(-1)).toEqual({ target: 'tetera_api', text: 'SLOW', limit: 10_000 })
  })

  it("let an older reading's answer go, and its end", async () => {
    const world = logsWorld()
    world.world.ring.push(entry(1, 'one'), entry(2, 'two'))
    const at = await tab(world)
    const text = at.shown.findAllComponents(TextField)[1]!
    const reading = () => at.shown.find('.records [role="status"]').exists()
    let first = () => undefined as void
    at.world.searchAfter = new Promise((done) => (first = done))
    await text.vm.$emit('update:modelValue', 'one')
    await vi.advanceTimersByTimeAsync(300)
    let second = () => undefined as void
    at.world.searchAfter = new Promise((done) => (second = done))
    await text.vm.$emit('update:modelValue', 'two')
    await vi.advanceTimersByTimeAsync(300)
    expect(at.searches().map((one) => one.text)).toEqual([undefined, 'one', 'two'])
    first()
    await flushPromises()
    expect(at.seqs()).toEqual([])
    expect(reading()).toBe(true)
    second()
    await flushPromises()
    expect(at.seqs()).toEqual([2])
    expect(reading()).toBe(false)
  })

  it('read again, list from the end, with nothing new', async () => {
    const at = await tab()
    at.list().vm.$emit('update:follow', false)
    await at.made(entry(4))
    expect(at.held().get('[role="status"]').text()).toBe('one new')
    await at.shown.findAllComponents(TextField)[1]!.vm.$emit('update:modelValue', 'line')
    await vi.advanceTimersByTimeAsync(300)
    expect(at.list().props('follow')).toBe(true)
    expect(at.held().exists()).toBe(false)
    expect(at.seqs()).toEqual([1, 2, 3, 4])
  })
})

describe('a record', () => {
  it('shows its fields on asking, and closes', async () => {
    const world = logsWorld()
    world.world.ring.push(
      entry(1),
      entry(2, 'moved', 'warn', 'tetera_api::stage', { x: '10', why: 'asked' }),
    )
    const at = await tab(world)
    expect(at.shown.find('[data-chosen]').exists()).toBe(false)
    await at.shown.get('[data-seq="2"]').trigger('click')
    expect(at.shown.get('[data-seq="2"]').attributes('aria-pressed')).toBe('true')
    expect(at.shown.get('[data-seq="1"]').attributes('aria-pressed')).toBe('false')
    const chosen = at.shown.get('[data-chosen]')
    expect(chosen.get('h2').text()).toBe('record 2')
    const facts = chosen
      .findAll('dl > div')
      .map((one) => [one.get('dt').text(), one.get('dd').text()])
    expect(facts.slice(1)).toEqual([
      ['logging.level', 'W'],
      ['logging.target', 'tetera_api::stage'],
      ['logging.message', 'moved'],
      ['x', '10'],
      ['why', 'asked'],
    ])
    expect(chosen.get('[data-fact="time"] dd').text()).toMatch(/^2026-12-14 \d\d:00:02$/)
    await chosen.getComponent(Button).trigger('click')
    expect(at.shown.find('[data-chosen]').exists()).toBe(false)
  })
})

describe("the log's files", () => {
  it('are each to download, with its size', async () => {
    const world = holding(1)
    world.world.files = [
      { name: 'tetera.log', bytes: 2_048, modified: '2026-12-14T09:00:00Z' },
      { name: 'tetera.log.1', bytes: 10_485_760, modified: '2026-12-13T09:00:00Z' },
    ]
    const at = await tab(world)
    const files = at.shown.findAll('[data-file]')
    expect(files.map((one) => one.attributes('data-file'))).toEqual(['tetera.log', 'tetera.log.1'])
    const link = files[0]!.get('a')
    expect(link.attributes('href')).toBe('/api/v1/logs/files/tetera.log')
    expect(link.attributes('download')).toBe('tetera.log')
    expect(files[1]!.get('.about').text()).toMatch(/^10\.0 MiB at 2026-12-13 /)
    // The name and its size, two words.
    expect(files[0]!.text()).toMatch(/^tetera\.log\s+2\.00 KiB at /)
  })

  it('are said to be none when the server keeps none', async () => {
    const at = await tab()
    expect(at.shown.get('.files .none').text()).toBe('no files')
  })
})

it('lets the tail go when the tab closes', async () => {
  const at = await tab()
  const socket = at.fake.last('logs')
  at.shown.unmount()
  mounted.length = 0
  await flushPromises()
  expect(socket.closedBy).toBeDefined()
})
