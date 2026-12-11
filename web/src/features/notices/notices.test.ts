// The notices' history in the status panel, and the count of those not yet read (P4.04b).
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { KEPT, useNotices } from '../../ui/notices'
import NoticeHistory from './NoticeHistory.vue'
import { useUnread } from './unread'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        overlays: { levels: { info: 'Information', warning: 'Warning', failure: 'Failed' } },
        history: { title: 'Notices', none: 'None yet' },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

beforeEach(() => setActivePinia(createPinia()))

describe('the notices not yet read', () => {
  it('are those raised since the history was last read, up to the hundred kept', () => {
    const notices = useNotices()
    const unread = useUnread()
    expect(unread.unread).toBe(0)
    unread.readAll()
    expect(unread.unread).toBe(0)
    notices.raise('info', 'one')
    notices.raise('failure', 'two')
    expect(unread.unread).toBe(2)
    unread.readAll()
    expect(unread.unread).toBe(0)
    for (let n = 0; n < KEPT + 20; n += 1) notices.raise('info', `n${n}`)
    expect(unread.unread).toBe(KEPT)
    unread.readAll()
    notices.raise('warning', 'three')
    expect(unread.unread).toBe(1)
  })
})

describe("the notices' history", () => {
  it('lists each, newest first, with its level named, its words, and its time', () => {
    const notices = useNotices()
    notices.raise('info', 'The stage is going home.')
    notices.raise('failure', 'The stage stopped.')
    const history = mount(NoticeHistory, { global: { plugins: [strings()] } })
    const items = history.findAll('li')
    expect(items.map((li) => li.attributes('data-level'))).toEqual(['failure', 'info'])
    expect(items[0]?.get('svg').attributes('aria-label')).toBe('Failed')
    expect(items[0]?.get('.text').text()).toBe('The stage stopped.')
    const time = items[1]?.get('time')
    expect(time?.text()).toMatch(/^\d\d:\d\d:\d\d$/)
    expect(Date.parse(time?.attributes('datetime') ?? '')).toBe(notices.history[1]?.at)
  })

  it('says when there are none', () => {
    const history = mount(NoticeHistory, { global: { plugins: [strings()] } })
    expect(history.find('ol').exists()).toBe(false)
    expect(history.text()).toBe('NoticesNone yet')
  })
})
