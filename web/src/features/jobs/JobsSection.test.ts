// The jobs in the status panel (P4.04b′): those running and queued, their progress and Cancel;
// the last ten ended, with how; and a job's log on asking.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it, vi } from 'vitest'
import { createI18n } from 'vue-i18n'
import { job, jobsWorld } from '../../../test/jobs'
import type { ConnectionState } from '../../api/connection'
import { useNotices } from '../../ui/notices'
import type { Job } from './jobs'
import JobsSection from './JobsSection.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        jobs: {
          kinds: { hardware: 'Hardware', compute: 'Compute' },
          states: {
            queued: 'Queued',
            running: 'Running',
            succeeded: 'Succeeded',
            failed: 'Failed',
            cancelled: 'Cancelled',
          },
          progress: 'progress of {name}',
          percent: '{percent} %',
          cancel: 'Cancel',
          cancelName: 'Cancel {name}',
          cancelling: 'Cancelling',
          log: 'no log | 1 line | {count} lines',
          finished: 'ended {time}',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

/** The section over `jobs`, on a connection `first`, its socket open and telling them. */
async function section(jobs: Job[], first: ConnectionState = 'online') {
  const world = jobsWorld(jobs, first)
  const pinia = createPinia()
  const shown = mount(JobsSection, {
    global: { plugins: [strings(), pinia], provide: world.provide },
    attachTo: document.body,
  })
  await flushPromises()
  if (first === 'online') {
    world.socket().open()
    await flushPromises()
  }
  const item = (one: Job) => shown.get(`[data-job="${one.id}"]`)
  const notices = () => useNotices(pinia).history.map((n) => [n.level, n.text])
  return { ...world, shown, item, notices }
}

describe('the jobs in the status panel', () => {
  it('shows those running and queued: their name, kind, state, progress and message', async () => {
    const running = job({ progress: 0.425, message: 'tile 17 of 40' })
    const queued = job({ state: 'queued', kind: 'compute', name: 'workflow' })
    const { shown, item } = await section([running, queued])
    expect(shown.findAll('li[data-job]').map((li) => li.attributes('data-state'))).toEqual([
      'running',
      'queued',
    ])
    expect(item(running).get('.head').text()).toBe('scanHardwareRunning')
    const bar = item(running).get('progress')
    expect([bar.attributes('value'), bar.attributes('max')]).toEqual(['0.425', '1'])
    expect(bar.attributes('aria-label')).toBe('progress of scan')
    expect(item(running).get('.progress').text()).toBe('43 %')
    expect(item(running).text()).toContain('tile 17 of 40')
    expect(item(queued).get('.head').text()).toBe('workflowComputeQueued')
    // A job waiting has no bar, not an empty one; nor a message it hasn't.
    expect(item(queued).find('progress').exists()).toBe(false)
    expect(item(queued).findAll('p')).toHaveLength(1)
  })

  it('cancels a job on the server, says so until it ends, and raises a refusal in its words', async () => {
    const running = job()
    const other = job({ state: 'queued' })
    const elsewhere = job({ state: 'queued', cancel_requested: true })
    const { item, world, tellActive, notices } = await section([running, other, elsewhere])
    const cancel = (one: Job) => item(one).get('button.button')
    // Asked for elsewhere, as the server says.
    tellActive()
    await flushPromises()
    expect(cancel(elsewhere).text()).toBe('Cancelling')
    expect(cancel(elsewhere).attributes('disabled')).toBeDefined()
    expect(cancel(running).text()).toBe('Cancel')
    expect(cancel(running).attributes('aria-label')).toBe('Cancel scan')
    await cancel(running).trigger('click')
    expect(cancel(running).text()).toBe('Cancelling')
    expect(cancel(running).attributes('disabled')).toBeDefined()
    await flushPromises()
    expect(world.asked).toContain(`POST /jobs/cancel {"id":"${running.id}"}`)
    // As the server says: its cancel asked for, still running.
    tellActive()
    await flushPromises()
    expect(cancel(running).text()).toBe('Cancelling')
    world.refusing = 'it has ended'
    await cancel(other).trigger('click')
    await flushPromises()
    expect(notices()).toEqual([['failure', 'it has ended']])
    expect(cancel(other).text()).toBe('Cancel')
    expect(cancel(other).attributes('disabled')).toBeUndefined()
  })

  it('shows the last ten ended: how, with an icon and a word, when, and why one failed or was cancelled', async () => {
    const done = job({ state: 'succeeded', finished: '2026-12-11T09:05:07Z' })
    const failed = job({ state: 'failed', error: 'no frame', finished: '2026-12-11T09:06:00Z' })
    const cancelled = job({ state: 'cancelled', error: 'the stage is in alarm; home it' })
    const { item } = await section([done, failed, cancelled])
    for (const [one, word, colour] of [
      [done, 'Succeeded', 'success'],
      [failed, 'Failed', 'danger'],
      [cancelled, 'Cancelled', 'text-muted'],
    ] as const) {
      expect(item(one).get('.state').text()).toBe(word)
      expect(item(one).get('.icon').attributes('style')).toBe(`color: var(--${colour});`)
      expect(item(one).find('.icon svg').exists()).toBe(true)
    }
    expect(item(done).text()).toMatch(/ended \d\d:\d\d:07/)
    expect(item(failed).get('.why').text()).toBe('no frame')
    expect(item(cancelled).get('.why').text()).toBe('the stage is in alarm; home it')
    expect(item(done).find('.why').exists()).toBe(false)
    // No time it hasn't.
    expect(item(cancelled).text()).not.toContain('ended')
  })

  it("shows a job's log on asking, each line with its time", async () => {
    const logged = job({
      state: 'succeeded',
      log: [
        { time: '2026-12-11T09:05:07Z', text: 'dataset d1 in p: 3 tiles' },
        { time: '2026-12-11T09:05:08Z', text: 'in focus at 12.50 µm' },
      ],
    })
    const silent = job({ state: 'failed' })
    const { item } = await section([logged, silent])
    const toggle = item(logged).get('.job-log button')
    expect(toggle.text()).toBe('2 lines')
    expect(toggle.attributes('aria-expanded')).toBe('false')
    expect(item(logged).find('.job-log ol').exists()).toBe(false)
    await toggle.trigger('click')
    expect(toggle.attributes('aria-expanded')).toBe('true')
    const list = item(logged).get('.job-log ol')
    expect(toggle.attributes('aria-controls')).toBe(list.attributes('id'))
    expect(list.findAll('li').map((li) => li.text())).toEqual([
      expect.stringMatching(/^\d\d:\d\d:07dataset d1 in p: 3 tiles$/),
      expect.stringMatching(/^\d\d:\d\d:08in focus at 12.50 µm$/),
    ])
    await toggle.trigger('click')
    expect(item(logged).find('.job-log ol').exists()).toBe(false)
    const none = item(silent).get('.job-log button')
    expect(none.text()).toBe('no log')
    await none.trigger('click')
    expect(item(silent).get('.job-log ol').text()).toBe('jobs.logEmpty')
  })

  it('says what it lacks: no server, nothing running, the ended not yet read, nothing ended', async () => {
    const lost = await section([job()], 'lost')
    expect(lost.shown.text()).toBe('jobs.titlejobs.unknown')
    const reading = jobsWorld([])
    reading.world.holding = true
    const pending = mount(JobsSection, {
      global: { plugins: [strings(), createPinia()], provide: reading.provide },
    })
    await flushPromises()
    reading.socket().open()
    await flushPromises()
    expect(pending.text()).toContain('jobs.reading')
    expect(pending.text()).not.toContain('jobs.noneEnded')
    reading.release()
    await vi.waitFor(() => expect(pending.text()).toContain('jobs.noneEnded'))
    const { shown, tellActive } = await section([])
    tellActive()
    await vi.waitFor(() => expect(shown.text()).toContain('jobs.noneActive'))
    expect(shown.text()).toContain('jobs.noneEnded')
    expect(shown.find('li').exists()).toBe(false)
  })
})
