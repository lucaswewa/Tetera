// The jobs (P4.04b′): their sums; their store against a server and its socket by hand, an event
// dropped among them; and their ends as notices, each once.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, type Pinia } from 'pinia'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { h } from 'vue'
import { createI18n } from 'vue-i18n'
import { job, jobsWorld } from '../../../test/jobs'
import type { ConnectionState } from '../../api/connection'
import { useNotices } from '../../ui/notices'
import { useJobEnds } from './ends'
import { hardwareJob, isJob, lastEnded, percent, readJobs } from './jobs'
import { useJobs } from './store'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        jobs: {
          said: {
            succeeded: '{name} done',
            failed: '{name} failed: {error}',
            cancelled: '{name} cancelled',
          },
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

/** The jobs' store, and their ends told, in a component of the app's world over `jobs`. */
async function store(jobs = [job()], first: ConnectionState = 'online') {
  const world = jobsWorld(jobs, first)
  const pinia: Pinia = createPinia()
  const shown = mount(
    {
      setup() {
        useJobEnds()
        return () => h('p')
      },
    },
    { global: { plugins: [strings(), pinia], provide: world.provide } },
  )
  await flushPromises()
  const jobsStore = useJobs(pinia)
  const lists = () => world.world.asked.filter((call) => call.startsWith('POST /jobs/list')).length
  const notices = () => useNotices(pinia).history.map((n) => [n.level, n.text])
  const ids = (list: readonly { id: string }[] | undefined) => list?.map((one) => one.id)
  return { ...world, shown, jobs: jobsStore, lists, notices, ids }
}

afterEach(() => vi.useRealTimers())

describe("the jobs' sums", () => {
  it('read a list of jobs, and nothing of another shape', () => {
    const one = job()
    expect(readJobs([one])).toEqual([one])
    expect(readJobs([])).toEqual([])
    for (const wrong of [
      undefined,
      { ...one },
      [{ ...one, id: 3 }],
      [{ ...one, name: undefined }],
      [{ ...one, state: 'paused' }],
      [{ ...one, progress: '0.5' }],
      [{ ...one, log: undefined }],
      [null],
    ]) {
      expect(readJobs(wrong), JSON.stringify(wrong)).toBeUndefined()
    }
    expect(isJob(one)).toBe(true)
  })

  it('keep the ten newest ended, newest first, as listed', () => {
    const listed = [
      job({ state: 'running' }),
      ...Array.from({ length: 12 }, (_, n) =>
        job({ state: (['succeeded', 'failed', 'cancelled'] as const)[n % 3] }),
      ),
      job({ state: 'queued' }),
    ]
    const ended = lastEnded(listed)
    expect(ended.map((one) => one.id)).toEqual(listed.slice(1, 11).map((one) => one.id))
  })

  it('give a share of a hundred, whole, within its ends', () => {
    expect([0, 0.004, 0.425, 0.996, 1, -0.5, 1.5].map(percent)).toEqual([
      0, 0, 43, 100, 100, 0, 100,
    ])
  })

  it('find the hardware job running, not one queued, nor a compute job', () => {
    const scan = job({ id: 's', kind: 'hardware', state: 'running', name: 'scan' })
    const queued = job({ id: 'q', kind: 'hardware', state: 'queued' })
    const compute = job({ id: 'c', kind: 'compute', state: 'running' })
    expect(hardwareJob(undefined)).toBeUndefined()
    expect(hardwareJob([compute, queued])).toBeUndefined()
    expect(hardwareJob([compute, queued, scan])?.name).toBe('scan')
  })
})

describe("the jobs' store", () => {
  it('follows those running and queued from Online, as the socket tells them; none without a server', async () => {
    const running = job({ progress: 0.25, message: 'tile 2 of 8' })
    const queued = job({ state: 'queued' })
    const { jobs, world, state, socket, tellActive, ids } = await store(
      [running, queued],
      'waiting',
    )
    expect(jobs.active).toBeUndefined()
    expect(world.asked).toEqual([])
    state.value = 'online'
    await flushPromises()
    socket().open()
    await flushPromises()
    running.progress = 0.5
    tellActive()
    await flushPromises()
    expect(ids(jobs.active)).toEqual([running.id, queued.id])
    expect(jobs.active?.[0]?.progress).toBe(0.5)
    state.value = 'lost'
    await flushPromises()
    expect(jobs.active).toBeUndefined()
  })

  it('reads the ended at the start, and again when an event says one ended, not for its progress', async () => {
    const running = job()
    const before = job({ state: 'succeeded' })
    const { jobs, lists, socket, tellChanged, ids } = await store([before, running])
    socket().open()
    expect(ids(jobs.ended)).toEqual([before.id])
    expect(lists()).toBe(1)
    running.progress = 0.5
    tellChanged(running)
    await flushPromises()
    expect(lists()).toBe(1)
    running.state = 'failed'
    tellChanged(running)
    await vi.waitFor(() => expect(ids(jobs.ended)).toEqual([running.id, before.id]))
    expect(lists()).toBe(2)
  })

  it('reads the ended again when a job leaves the active list, its event dropped, and patches nothing', async () => {
    const first = job()
    const second = job({ state: 'queued' })
    const { jobs, socket, tellActive, tellChanged, ids } = await store([first, second])
    socket().open()
    tellActive()
    await flushPromises()
    expect(jobs.active?.map((one) => one.state)).toEqual(['running', 'queued'])
    // The first ends and the second starts: the first's event is dropped, as the server's
    // broker drops one when five wait; the second's comes, and then the list.
    first.state = 'succeeded'
    second.state = 'running'
    tellChanged(second)
    tellActive()
    await vi.waitFor(() => expect(ids(jobs.ended)).toEqual([first.id]))
    expect(ids(jobs.active)).toEqual([second.id])
    expect(jobs.active?.[0]?.state).toBe('running')
  })

  it("follows them once the Things' descriptions are read, if not the first time", async () => {
    const running = job()
    const { jobs, world, state, socket, tellActive, lists, ids } = await store([running], 'waiting')
    world.unread = 1
    state.value = 'online'
    await flushPromises()
    expect(lists()).toBe(0)
    state.value = 'lost'
    await flushPromises()
    state.value = 'online'
    await vi.waitFor(() => expect(lists()).toBe(1))
    socket().open()
    tellActive()
    await vi.waitFor(() => expect(ids(jobs.active)).toEqual([running.id]))
  })

  it('follows them once: back Online, the ended read once, and an end once', async () => {
    const running = job()
    const { jobs, state, socket, tellChanged, lists } = await store([running])
    socket().open()
    state.value = 'lost'
    await flushPromises()
    state.value = 'online'
    await vi.waitFor(() => expect(lists()).toBe(2))
    running.state = 'succeeded'
    tellChanged(running)
    await vi.waitFor(() => expect(jobs.ended).toHaveLength(1))
    await flushPromises()
    expect(lists()).toBe(3)
  })

  it("aren't known once the server hasn't confirmed them for 5 s", async () => {
    vi.useFakeTimers()
    const { jobs, socket, tellActive } = await store([job()])
    socket().open()
    tellActive()
    await vi.advanceTimersByTimeAsync(0)
    expect(jobs.active).toHaveLength(1)
    socket().drop()
    await vi.advanceTimersByTimeAsync(4_900)
    expect(jobs.active).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(200)
    expect(jobs.active).toBeUndefined()
  })

  it('reads one list at a time, and once more after if asked meanwhile', async () => {
    const { jobs, world, lists, release } = await store([job({ state: 'succeeded' })])
    world.holding = true
    const reads = [jobs.readEnded(), jobs.readEnded(), jobs.readEnded()]
    await flushPromises()
    expect(lists()).toBe(2)
    world.jobs.push(job({ state: 'cancelled' }))
    release()
    await flushPromises()
    release()
    await Promise.all(reads)
    expect(lists()).toBe(3)
    expect(jobs.ended).toHaveLength(2)
  })

  it('keeps the ended as they were when a read fails, and reads them again when the server is back', async () => {
    const ended = job({ state: 'succeeded' })
    const { jobs, world, api, state, lists, ids } = await store([ended])
    const failing = vi.spyOn(api, 'call').mockRejectedValueOnce(new Error('gone'))
    await jobs.readEnded()
    expect(ids(jobs.ended)).toEqual([ended.id])
    failing.mockRestore()
    world.jobs.push(job({ state: 'failed' }))
    state.value = 'lost'
    await flushPromises()
    const before = lists()
    state.value = 'online'
    await vi.waitFor(() => expect(lists()).toBe(before + 1))
    expect(jobs.ended).toHaveLength(2)
  })

  it('cancels a job on the server, and throws what it refuses, in its words', async () => {
    const running = job()
    const { jobs, world } = await store([running])
    await jobs.cancel(running.id)
    expect(world.asked).toContain(`POST /jobs/cancel {"id":"${running.id}"}`)
    world.refusing = 'no job job-x'
    await expect(jobs.cancel('job-x')).rejects.toThrow('no job job-x')
  })
})

describe("the jobs' ends", () => {
  it('say none ended before the first read, and each after, once, oldest first', async () => {
    const before = job({ state: 'succeeded', name: 'capture' })
    const a = job({ name: 'scan' })
    const b = job({ name: 'workflow', kind: 'compute' })
    const c = job({ name: 'autofocus', state: 'queued' })
    const { jobs, socket, tellChanged, notices } = await store([before, a, b, c])
    socket().open()
    expect(notices()).toEqual([])
    a.state = 'succeeded'
    b.state = 'failed'
    b.error = 'it is meant to fail'
    c.state = 'cancelled'
    tellChanged(c)
    await vi.waitFor(() => expect(jobs.ended).toHaveLength(4))
    await jobs.readEnded()
    expect(notices()).toEqual([
      ['info', 'autofocus cancelled'],
      ['failure', 'workflow failed: it is meant to fail'],
      ['success', 'scan done'],
    ])
  })

  it('are told from their mounting, the ended read before it the first known', async () => {
    const before = job({ state: 'failed', name: 'capture', error: 'no frame' })
    const running = job({ name: 'workflow' })
    const world = jobsWorld([before, running])
    const pinia = createPinia()
    const host = (setup: () => void) =>
      mount(
        { setup: () => (setup(), () => h('p')) },
        { global: { plugins: [strings(), pinia], provide: world.provide } },
      )
    host(() => void useJobs())
    await vi.waitFor(() => expect(useJobs(pinia).ended).toHaveLength(1))
    host(useJobEnds)
    running.state = 'succeeded'
    await useJobs(pinia).readEnded()
    await flushPromises()
    expect(useNotices(pinia).history.map((n) => n.text)).toEqual(['workflow done'])
  })

  it('say a job that ended while the server was away, once it is back', async () => {
    const running = job()
    const { state, notices } = await store([running])
    state.value = 'lost'
    await flushPromises()
    running.state = 'succeeded'
    state.value = 'online'
    await vi.waitFor(() => expect(notices()).toEqual([['success', 'scan done']]))
  })
})
