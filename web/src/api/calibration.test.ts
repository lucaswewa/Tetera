// Whether a pixel's size is nominal (P4.07a″): only once it is known that the objective fitted
// has no calibration's geometry, so nothing says so for a moment as a page opens.
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { expect, it } from 'vitest'
import { calibrationFor, OBJECTIVES } from '../../test/camera'
import { scanWorld } from '../../test/scan'
import { useCalibration } from './calibration'

/** The calibration as a component has it, over a server by hand, its reads as `world` has them. */
async function used(world: ReturnType<typeof scanWorld>) {
  let found!: ReturnType<typeof useCalibration>
  mount(
    {
      setup() {
        found = useCalibration()
        return () => null
      },
    },
    { global: { plugins: [createPinia()], provide: world.provide } },
  )
  await flushPromises()
  world.fake.last('objective').open()
  await flushPromises()
  return found
}

it("isn't nominal until the calibration is read, and is then, with none", async () => {
  const world = scanWorld()
  let read!: () => void
  world.world.slow['/calibration/current'] = new Promise((go) => (read = go))
  const { objective, nominal } = await used(world)
  expect([objective.value?.name, nominal.value]).toEqual(['20x', false])
  read()
  await flushPromises()
  expect(nominal.value).toBe(true)
})

it("isn't nominal with a calibration's geometry, or with none fitted", async () => {
  const world = scanWorld()
  world.world.calibration = calibrationFor('20x', 0.12)
  const { nominal, geometry } = await used(world)
  expect([nominal.value, geometry.value !== undefined]).toEqual([false, true])
  world.world.calibration = null
  world.tell('objective', 'current', null)
  await flushPromises()
  expect(nominal.value).toBe(false)
})

it('is nominal with a calibration that measured no geometry', async () => {
  const world = scanWorld()
  world.world.calibration = { ...calibrationFor('20x', 0.12), geometry: null } as never
  const { nominal } = await used(world)
  expect(nominal.value).toBe(true)
})

it("isn't nominal by another objective's calibration, until its own is read", async () => {
  const world = scanWorld()
  world.world.calibration = calibrationFor('20x', 0.12)
  const { nominal } = await used(world)
  let read!: () => void
  world.world.slow['/calibration/current'] = new Promise((go) => (read = go))
  world.world.calibration = null
  world.tell('objective', 'current', OBJECTIVES['10x'])
  await flushPromises()
  expect(nominal.value).toBe(false)
  read()
  await flushPromises()
  expect(nominal.value).toBe(true)
})
