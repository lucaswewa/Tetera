// The report of the run that found a frame's outlines (P4.10b′), its Markdown made into a page by
// the server and shown in a sandboxed frame (P4.10d).
import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import FoundSummary from './FoundSummary.vue'

const REPORT = {
  artifact: 'id summary/1',
  name: 'summary',
  dataset: 'kidney',
  path: 'artifacts/id summary/1/report.md',
}

describe('the run’s summary', () => {
  it('is its report’s page, in a frame that runs and fetches nothing, under its name', () => {
    const wrapper = mount(FoundSummary, { props: { report: REPORT } })
    const frame = wrapper.get('iframe')
    // The server's page of it, not its file: its Markdown made into HTML there.
    expect(frame.attributes('src')).toBe('/api/v1/reports/id%20summary%2F1')
    // Sandboxed wholly: no scripts, no forms, no origin of the app's.
    expect(frame.attributes('sandbox')).toBe('')
    expect(frame.attributes('title')).toBe('summary')
    const heading = wrapper.get('h2')
    expect(heading.text()).toBe('summary')
    expect(heading.classes()).toContain('visually-hidden')
    expect(wrapper.get('section').attributes('aria-labelledby')).toBe(heading.attributes('id'))
  })

  it('shows another report as it is chosen', async () => {
    const wrapper = mount(FoundSummary, { props: { report: REPORT } })
    await wrapper.setProps({ report: { ...REPORT, artifact: 'other', name: 'counts' } })
    expect(wrapper.get('iframe').attributes('src')).toBe('/api/v1/reports/other')
    expect(wrapper.get('iframe').attributes('title')).toBe('counts')
  })
})
