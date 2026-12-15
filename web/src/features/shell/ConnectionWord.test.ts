import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { nextTick, shallowRef } from 'vue'
import { createI18n } from 'vue-i18n'
import { CONNECTION, type ConnectionState } from '../../api/connection'
import ConnectionWord from './ConnectionWord.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        shell: {
          connection: {
            server: 'The server:',
            waiting: 'Waiting',
            online: 'Online',
            lost: 'Lost',
            mismatch: 'Mismatch',
            restarting: 'Restarting',
          },
        },
      },
    },
  })

describe("the connection's word", () => {
  it('says each state in one word, and the whole to a screen reader, politely', async () => {
    const state = shallowRef<ConnectionState>('waiting')
    const restarting = shallowRef(false)
    let started = 0
    const word = mount(ConnectionWord, {
      global: {
        plugins: [strings()],
        provide: {
          [CONNECTION as symbol]: { state, restarting, start: () => (started += 1) },
        },
      },
    })
    expect(started).toBe(1)
    const shown = word.find('[role="status"]')
    expect(shown.find('.visually-hidden').text()).toBe('The server:')
    for (const [now, said] of [
      ['waiting', 'Waiting'],
      ['online', 'Online'],
      ['lost', 'Lost'],
      ['mismatch', 'Mismatch'],
    ] as const) {
      state.value = now
      await nextTick()
      expect(shown.attributes('data-state')).toBe(now)
      expect(shown.text()).toBe(`The server: ${said}`)
    }
    // Away for a restart the app asked for.
    state.value = 'lost'
    restarting.value = true
    await nextTick()
    expect(shown.attributes('data-state')).toBe('restarting')
    expect(shown.text()).toBe('The server: Restarting')
  })
})
