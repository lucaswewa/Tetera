// The ROI's statistics (P4.05b′): followed from the preview's socket only while shown, and shown
// only once the server says they are of this ROI; until then, as after each move, being worked
// out.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { describe, expect, it } from 'vitest'
import { createI18n } from 'vue-i18n'
import { cameraWorld } from '../../../test/camera'
import { observing, valueOf } from '../../../test/sockets'
import RoiStatistics from './RoiStatistics.vue'
import type { Box } from './view'

const strings = () =>
  createI18n({
    legacy: false,
    locale: 'en',
    messages: {
      en: {
        live: {
          roiStatistics: '{width}×{height} at {x},{y}',
          working: '(working)',
          none: '-',
          red: 'R',
          green: 'G',
          blue: 'B',
        },
      },
    },
    missingWarn: false,
    fallbackWarn: false,
  })

const ROI: Box = { x: 100, y: 50, width: 40, height: 30 }

/** The statistics of `region`, as much of them as the table reads. */
const of = (region: Box, mean = 120.25) => ({
  seq: 7,
  region,
  roi: [
    { mean, std: 4.66, min: 101, max: 140, count: 300 },
    { mean: 98.04, std: 3.25, min: 80, max: 117, count: 600 },
    { mean: 64.5, std: 2.04, min: 50, max: 79, count: 300 },
  ],
})

/** The rows while the statistics are worked out. */
const WORKING = ['R', 'G', 'B'].map((colour) => [colour, '-', '-', '-', '-'])

async function table() {
  const world = cameraWorld()
  const wrapper = mount(RoiStatistics, {
    props: { roi: ROI },
    global: { plugins: [strings(), createPinia()], provide: world.provide },
  })
  await flushPromises()
  const socket = world.previewSocket()
  socket.open()
  await flushPromises()
  const tell = async (value: unknown) => {
    socket.tell(valueOf('statistics', value))
    await flushPromises()
  }
  const rows = () =>
    wrapper.findAll('tbody tr').map((row) => row.findAll('th, td').map((cell) => cell.text()))
  return { wrapper, socket, tell, rows }
}

describe("the ROI's statistics", () => {
  it('are followed from the socket, and worked out until the server’s are this ROI’s', async () => {
    const { wrapper, socket, tell, rows } = await table()
    expect(socket.sent).toContainEqual(observing('statistics'))
    expect(wrapper.get('caption').text()).toBe('40×30 at 100,50 (working)')
    expect(wrapper.attributes('data-statistics')).toBe('working')
    // Its three rows, so the view doesn't change size as they come; the caption says why, to a
    // reader.
    expect(rows()).toEqual(WORKING)
    await tell(null)
    expect(rows()).toEqual(WORKING)
    await tell(of({ ...ROI, x: 101 }))
    expect(wrapper.attributes('data-statistics')).toBe('working')
    await tell(of(ROI))
    expect(wrapper.attributes('data-statistics')).toBe('shown')
    expect(wrapper.get('caption').text()).toBe('40×30 at 100,50')
    expect(rows()).toEqual([
      ['R', '120.3', '4.7', '101', '140'],
      ['G', '98.0', '3.3', '80', '117'],
      ['B', '64.5', '2.0', '50', '79'],
    ])
  })

  it('go back to being worked out when the ROI moves, until the server’s follow it', async () => {
    const { wrapper, tell, rows } = await table()
    await tell(of(ROI))
    const moved = { ...ROI, y: 60 }
    await wrapper.setProps({ roi: moved })
    expect(wrapper.get('caption').text()).toBe('40×30 at 100,60 (working)')
    expect(rows()).toEqual(WORKING)
    await tell(of(moved, 7.5))
    expect(rows()[0]).toEqual(['R', '7.5', '4.7', '101', '140'])
  })

  it('are no longer followed once gone', async () => {
    const { wrapper, socket } = await table()
    wrapper.unmount()
    await flushPromises()
    // No one else follows the preview: its socket closes.
    expect(socket.closedBy).toEqual({ code: 1000, reason: 'no one follows the Thing' })
  })
})
