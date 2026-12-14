// The report of the run that found a frame's outlines (P4.10b′), shown as the text it is.
import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { API } from '../../api/client'
import { answering, type Recorded } from '../../../test/fetch'
import FoundSummary from './FoundSummary.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        outlines: {
          summary: {
            reading: 'Reading the summary…',
            unread: "The summary can't be read: {why}",
          },
        },
      },
    },
  })
const REPORT = {
  artifact: 'id-summary',
  name: 'summary',
  dataset: 'kidney',
  path: 'artifacts/id-summary/report.md',
}

function summary(answer: Recorded) {
  const { api, asked } = answering(() => answer)
  const wrapper = mount(FoundSummary, {
    props: { report: REPORT },
    global: { plugins: [strings()], provide: { [API as symbol]: api } },
  })
  return { wrapper, asked }
}

describe('the run’s summary', () => {
  it('is its report’s Markdown, as the text it is, under its name', async () => {
    const { wrapper, asked } = summary({
      status: 200,
      type: 'text/markdown',
      body: '# Nuclei\n\n2,000 found.\n',
    })
    expect(wrapper.get('[role="status"]').text()).toBe('Reading the summary…')
    await flushPromises()
    expect(new URL(asked[0]!.url).pathname).toBe(
      '/api/v1/datasets/kidney/files/artifacts/id-summary/report.md',
    )
    expect(wrapper.get('h2').text()).toBe('summary')
    expect(wrapper.get('h2').classes()).toContain('visually-hidden')
    const text = wrapper.get('pre')
    expect(text.element.textContent).toBe('# Nuclei\n\n2,000 found.\n')
    expect(text.attributes('tabindex')).toBe('0')
    expect(text.attributes('aria-labelledby')).toBe(wrapper.get('h2').attributes('id'))
  })

  it('says why it can’t be read', async () => {
    const { wrapper } = summary({
      status: 404,
      type: 'text/plain; charset=utf-8',
      body: 'dataset kidney has no file "artifacts/x/gone"',
    })
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toContain("The summary can't be read:")
    expect(wrapper.find('pre').exists()).toBe(false)
  })
})
