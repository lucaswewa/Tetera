// The table of the run that found a frame's outlines (P4.10b′): read with its columns' units,
// sorted by a heading, a hundred rows a page; a row's key showing its outline, and the outline
// chosen marking its row on its page.
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { API } from '../../api/client'
import { answering, type Recorded } from '../../../test/fetch'
import FoundTable from './FoundTable.vue'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        outlines: {
          table: {
            reading: 'Reading the table…',
            unread: "The table can't be read: {why}",
            none: 'The table has no rows.',
            rows: 'Rows {from} to {to} of {n}',
            before: 'The rows before',
            after: 'The rows after',
            show: 'Show {key} on the picture',
            unit: '{name} ({unit})',
            yes: 'yes',
            no: 'no',
          },
        },
      },
    },
  })

const ABOUT = {
  columns: [
    { name: 'nucleus', type: 'integer' },
    { name: 'area', type: 'number', unit: 'µm²' },
    { name: 'note', type: 'text' },
    { name: 'edge', type: 'boolean' },
  ],
}
/** A table of `n` rows: nucleus k has area 1,000 − k, and is at the edge every third. */
const csv = (n: number) =>
  'nucleus,area,note,edge\r\n' +
  Array.from(
    { length: n },
    (_, k) => `${k + 1},${1_000 - (k + 1) + 0.25},n${k + 1},${(k + 1) % 3 === 0}\r\n`,
  ).join('')
const TABLE = {
  artifact: 'id-nuclei',
  name: 'nuclei',
  about: ABOUT,
  dataset: 'kidney',
  path: 'artifacts/id-nuclei/table.csv',
}

let scrolled: Element[] = []
beforeEach(() => {
  scrolled = []
  Element.prototype.scrollIntoView = function (this: Element) {
    scrolled.push(this)
  }
})
afterEach(() => {
  delete (Element.prototype as Partial<Element>).scrollIntoView
})

async function table(
  answer: Recorded = { status: 200, type: 'text/csv', body: csv(250) },
  props: Record<string, unknown> = {},
) {
  const { api, asked } = answering(() => answer)
  const wrapper = mount(FoundTable, {
    props: { table: TABLE, ...props },
    global: { plugins: [strings()], provide: { [API as symbol]: api } },
  })
  const keys = () => wrapper.findAll('tbody tr').map((row) => row.attributes('data-key'))
  const press = async (label: string) => {
    await wrapper
      .findAll('button')
      .find((one) => one.text() === label)!
      .trigger('click')
    await flushPromises()
  }
  return { wrapper, asked, keys, press }
}

describe('the run’s table', () => {
  it('is read from its file, its headings with their units, a hundred rows a page', async () => {
    const { wrapper, asked, keys } = await table()
    expect(wrapper.get('[role="status"]').text()).toBe('Reading the table…')
    await flushPromises()
    expect(new URL(asked[0]!.url).pathname).toBe(
      '/api/v1/datasets/kidney/files/artifacts/id-nuclei/table.csv',
    )
    // Its heading heard, not seen: the switch over it shows its name.
    expect(wrapper.get('h2').text()).toBe('nuclei')
    expect(wrapper.get('h2').classes()).toContain('visually-hidden')
    expect(wrapper.findAll('thead th').map((one) => one.text())).toEqual([
      'nucleus',
      'area (µm²)',
      'note',
      'edge',
    ])
    // The keys and text to the start, as they are read; numbers to the end.
    expect(wrapper.findAll('thead th').map((one) => one.classes('text'))).toEqual([
      true,
      false,
      true,
      false,
    ])
    expect(keys()).toHaveLength(100)
    expect(keys()[0]).toBe('1')
    expect(
      wrapper
        .get('tbody tr')
        .findAll('th, td')
        .map((one) => one.text()),
    ).toEqual(['1', '999.3', 'n1', 'no'])
    expect(wrapper.findAll('tbody tr')[2]!.findAll('td')[2]!.text()).toBe('yes')
    expect(wrapper.get('[data-rows]').text()).toBe('Rows 1 to 100 of 250')
    // Named by its heading, and reached by the keyboard to scroll.
    const region = wrapper.get('[role="region"]')
    expect(region.attributes('tabindex')).toBe('0')
    expect(region.attributes('aria-labelledby')).toBe(wrapper.get('h2').attributes('id'))
  })

  it('goes from page to page', async () => {
    const { wrapper, keys, press } = await table()
    await flushPromises()
    const button = (label: string) => wrapper.findAll('button').find((one) => one.text() === label)!
    expect(button('The rows before').attributes('disabled')).toBeDefined()
    await press('The rows after')
    expect(keys()[0]).toBe('101')
    await press('The rows after')
    expect(keys()).toHaveLength(50)
    expect(wrapper.get('[data-rows]').text()).toBe('Rows 201 to 250 of 250')
    expect(button('The rows after').attributes('disabled')).toBeDefined()
    await press('The rows before')
    expect(keys()[0]).toBe('101')
    // Sorted: from the first page again, the smallest first.
    await wrapper.findAll('thead th')[1]!.get('button').trigger('click')
    expect(keys()[0]).toBe('250')
    expect(wrapper.get('[data-rows]').text()).toBe('Rows 1 to 100 of 250')
  })

  it('counts its rows in thousands as the language does', async () => {
    const { wrapper, press } = await table({ status: 200, type: 'text/csv', body: csv(1_050) })
    await flushPromises()
    expect(wrapper.get('[data-rows]').text()).toBe('Rows 1 to 100 of 1,050')
    for (let k = 0; k < 10; k++) await press('The rows after')
    expect(wrapper.get('[data-rows]').text()).toBe('Rows 1,001 to 1,050 of 1,050')
  })

  it('has no pages for a hundred rows or fewer', async () => {
    const { wrapper, keys } = await table({ status: 200, type: 'text/csv', body: csv(100) })
    await flushPromises()
    expect(keys()).toHaveLength(100)
    expect(wrapper.find('[data-rows]').exists()).toBe(false)
    expect(wrapper.findAll('button').map((one) => one.text())).not.toContain('The rows after')
  })

  it('is sorted by a heading, ascending first, then descending', async () => {
    const { wrapper, keys } = await table({ status: 200, type: 'text/csv', body: csv(5) })
    await flushPromises()
    const heading = (n: number) => wrapper.findAll('thead th')[n]!
    expect(heading(1).attributes('aria-sort')).toBe('none')
    expect(heading(1).find('svg').exists()).toBe(false)
    await heading(1).get('button').trigger('click')
    expect(heading(1).attributes('aria-sort')).toBe('ascending')
    expect(keys()).toEqual(['5', '4', '3', '2', '1'])
    const up = heading(1).get('svg path').attributes('d')
    await heading(1).get('button').trigger('click')
    expect(heading(1).attributes('aria-sort')).toBe('descending')
    expect(heading(1).get('svg path').attributes('d')).not.toBe(up)
    expect(keys()).toEqual(['1', '2', '3', '4', '5'])
    // Another column: ascending again.
    await heading(3).get('button').trigger('click')
    expect(heading(3).attributes('aria-sort')).toBe('ascending')
    expect(heading(1).attributes('aria-sort')).toBe('none')
    expect(keys()).toEqual(['1', '2', '4', '5', '3'])
  })

  it('shows a row’s outline as its key is pressed', async () => {
    const { wrapper } = await table({ status: 200, type: 'text/csv', body: csv(5) })
    await flushPromises()
    const key = wrapper.findAll('tbody th button')[3]!
    expect(key.attributes('aria-label')).toBe('Show 4 on the picture')
    await key.trigger('click')
    expect(wrapper.emitted('show')).toEqual([['4']])
  })

  it('has no key to press for a row without one, and doesn’t mark it with none chosen', async () => {
    const body = 'nucleus,area,note,edge\r\n,1,a,true\r\n2,2,b,false\r\n'
    const { wrapper } = await table({ status: 200, type: 'text/csv', body })
    await flushPromises()
    expect(wrapper.findAll('tbody tr')[0]!.find('button').exists()).toBe(false)
    expect(wrapper.findAll('tbody tr')[1]!.find('button').exists()).toBe(true)
    expect(wrapper.find('tr[aria-current="true"]').exists()).toBe(false)
  })

  it('stays at its first page with none chosen, a row without a key further on', async () => {
    const body = csv(250).replace('\r\n150,', '\r\n,')
    const { keys } = await table({ status: 200, type: 'text/csv', body })
    await flushPromises()
    expect(keys()[0]).toBe('1')
    expect(scrolled).toEqual([])
  })

  it('marks the outline chosen’s row, its page shown and the row scrolled to', async () => {
    const { wrapper, keys } = await table(undefined, { chosen: '150' })
    await flushPromises()
    expect(keys()[0]).toBe('101')
    const marked = wrapper.findAll('tr[aria-current="true"]')
    expect(marked.map((one) => one.attributes('data-key'))).toEqual(['150'])
    expect(scrolled).toEqual([marked[0]!.element])
    await wrapper.setProps({ chosen: '3' })
    await flushPromises()
    expect(keys()[0]).toBe('1')
    expect(wrapper.get('tr[aria-current="true"]').attributes('data-key')).toBe('3')
    await wrapper.setProps({ chosen: undefined })
    await flushPromises()
    expect(wrapper.find('tr[aria-current="true"]').exists()).toBe(false)
    expect(keys()[0]).toBe('1')
  })

  it('shows the chosen row’s page as it is sorted', async () => {
    const { wrapper, keys } = await table(undefined, { chosen: '50' })
    await flushPromises()
    expect(keys()[0]).toBe('1')
    // By area ascending: nucleus 250 first, 50 the 201st.
    await wrapper.findAll('thead th')[1]!.get('button').trigger('click')
    await flushPromises()
    expect(keys()[0]).toBe('50')
    expect(wrapper.get('[data-rows]').text()).toBe('Rows 201 to 250 of 250')
  })

  it('leaves the page as it is for a chosen outline without a row', async () => {
    const { wrapper, keys, press } = await table()
    await flushPromises()
    await press('The rows after')
    await wrapper.setProps({ chosen: '999' })
    await flushPromises()
    expect(keys()[0]).toBe('101')
    expect(scrolled).toEqual([])
  })

  it('says it has no rows', async () => {
    const { wrapper } = await table({ status: 200, type: 'text/csv', body: csv(0) })
    await flushPromises()
    expect(wrapper.get('.none').text()).toBe('The table has no rows.')
    expect(wrapper.find('table').exists()).toBe(false)
  })

  it('says why it can’t be read: refused, or not the columns its artifact says', async () => {
    const { wrapper } = await table({
      status: 404,
      type: 'text/plain; charset=utf-8',
      body: 'dataset kidney has no file "artifacts/x/gone"',
    })
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toBe(
      'The table can\'t be read: dataset kidney has no file "artifacts/x/gone"',
    )
    const { wrapper: other } = await table({ status: 200, type: 'text/csv', body: 'x,y\r\n' })
    await flushPromises()
    expect(other.get('[role="alert"]').text()).toBe(
      "The table can't be read: the table’s columns are x, y, not those its artifact says",
    )
    const { wrapper: unsaid } = await table(undefined, { table: { ...TABLE, about: {} } })
    await flushPromises()
    expect(unsaid.get('[role="alert"]').text()).toContain('doesn’t say what its columns are')
  })
})
