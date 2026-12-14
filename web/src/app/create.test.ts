import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { takeConsole } from '../../test/console'
import { fakePreviews } from '../../test/preview'
import { defineComponent, h } from 'vue'
import { createMemoryHistory, RouterView } from 'vue-router'
import { createTeteraApp } from './create'
import { createStrings } from './i18n'
import { createAppRouter } from './router'
import en from './strings/en'

describe('the app', () => {
  it('opens Control at #/, in the shell, its strings translated', async () => {
    const app = createTeteraApp(
      createMemoryHistory(),
      undefined,
      undefined,
      undefined,
      fakePreviews().previews,
    )
    const root = document.createElement('div')
    document.body.append(root)
    app.mount(root)
    const router = app.config.globalProperties.$router
    await router.push('/')
    await router.isReady()
    await flushPromises()
    // The tab is loaded when first opened.
    const heading = await vi.waitFor(() => {
      const found = root.querySelector('main h1')
      if (found === null) throw new Error('the tab is still loading')
      return found
    })
    expect(router.currentRoute.value.name).toBe('control')
    expect(heading.textContent).toBe(en.tabs.control.title)
    expect(root.querySelector('nav [aria-current="page"]')?.textContent).toBe(en.tabs.control.label)
    expect(root.textContent).not.toContain('tabs.')
    app.unmount()
    root.remove()
  })

  it('routes on the hash, so the server needs no route but the page', async () => {
    const router = createAppRouter()
    mount(defineComponent({ render: () => h(RouterView) }), {
      global: { plugins: [router, createStrings()] },
    })
    await router.push('/dev/gallery/controls')
    await flushPromises()
    expect(window.location.hash).toBe('#/dev/gallery/controls')
    expect(router.options.history.base).toContain('#')
  })
})

describe("the app's look", () => {
  it("is applied from the start, and the Settings tab's Display section chooses it", async () => {
    const kept = new Map([['tetera.look', '{"theme":"dark","accent":"fern"}']])
    const root = document.createElement('html')
    const app = createTeteraApp(
      createMemoryHistory(),
      {
        kept: { read: (key) => kept.get(key), keep: (key, value) => kept.set(key, value) },
        computer: { scheme: () => 'light', onScheme: () => () => undefined },
        root,
      },
      undefined,
      undefined,
      fakePreviews().previews,
    )
    expect({ ...root.dataset }).toEqual({ theme: 'dark', accent: 'fern' })
    const mounted = document.createElement('div')
    document.body.append(mounted)
    app.mount(mounted)
    const router = app.config.globalProperties.$router
    await router.push('/settings/display')
    // The chooser is loaded when first shown, with the tab.
    const theme = await vi.waitFor(() => {
      const select = mounted.querySelector('select')
      if (select === null) throw new Error('the chooser is still loading')
      return select
    })
    expect(mounted.querySelector('main h1')?.textContent).toBe(en.tabs.settings.title)
    expect(mounted.querySelector('[data-section="display"] h2')?.textContent).toBe(
      en.settings.section.display,
    )
    expect(theme?.value).toBe('dark')
    theme.value = 'light'
    theme.dispatchEvent(new Event('change'))
    expect({ ...root.dataset }).toEqual({ theme: 'light', accent: 'fern' })
    expect(kept.get('tetera.look')).toBe('{"theme":"light","accent":"fern"}')
    app.unmount()
    mounted.remove()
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
