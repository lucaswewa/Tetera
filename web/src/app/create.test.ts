import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { takeConsole } from '../../test/console'
import { defineComponent, h } from 'vue'
import { createMemoryHistory, RouterView } from 'vue-router'
import { createTeteraApp } from './create'
import { createStrings } from './i18n'
import { createAppRouter } from './router'
import en from './strings/en'

describe('the app', () => {
  it('shows the first page at #/, its strings translated', async () => {
    const app = createTeteraApp(createMemoryHistory())
    const root = document.createElement('div')
    document.body.append(root)
    app.mount(root)
    const router = app.config.globalProperties.$router
    await router.push('/')
    await router.isReady()
    await flushPromises()
    expect(root.querySelector('h1')?.textContent).toBe(en.app.name)
    expect(root.querySelector('p')?.textContent).toBe(en.welcome.building)
    expect(root.textContent).not.toContain('welcome.building')
    app.unmount()
    root.remove()
  })

  it('routes on the hash, so the server needs no route but the page', async () => {
    const router = createAppRouter()
    mount(defineComponent({ render: () => h(RouterView) }), {
      global: { plugins: [router, createStrings()] },
    })
    await router.push('/')
    await flushPromises()
    expect(window.location.hash).toBe('#/')
    expect(router.options.history.base).toContain('#')
  })
})

describe('the test setup', () => {
  it('catches what a test writes to the console, which fails it', () => {
    // Broken on purpose: a warning, as Vue gives one. Taken here, so this test passes.
    // eslint-disable-next-line no-console -- the console written to on purpose
    console.warn('a warning')
    expect(takeConsole()).toEqual(['console.warn: a warning'])
  })
})
