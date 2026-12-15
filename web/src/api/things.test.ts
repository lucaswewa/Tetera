// @vitest-environment node
// The Things' descriptions (P4.03a′): read as a server gave them, their forms' paths found, and
// a property read and written, and an action started, at those paths.
import { describe, expect, it } from 'vitest'
import answers from '../../test/answers.json'
import { answering } from '../../test/fetch'
import things from '../../test/things.json'
import { descriptions, formFor, readAt, startAt, writeAt, type ThingDescription } from './things'

const camera = things.descriptions.camera as ThingDescription

describe("the Things' descriptions", () => {
  it('are read, each by its name', async () => {
    const { api, asked } = answering(() => ({
      status: 200,
      type: 'application/json',
      body: things.descriptions,
    }))
    const read = await descriptions(api)
    expect(Object.keys(read)).toEqual([
      'camera',
      'stage',
      'status',
      'jobs',
      'preview',
      'objective',
      'illumination',
      'calibration',
      'datasets',
      'system',
      'scan',
      'autofocus',
      'workflows',
      'extensions',
      'pipeline',
      'workspace',
      'reports',
      'settings',
      'logs',
      'simulation',
      'power',
    ])
    expect(read.camera?.title).toBe('CameraThing')
    expect(asked[0]?.url).toBe('http://tetera.test/thing_descriptions/')
  })

  it("give each affordance's path for what it does, an op alone or among others", () => {
    const exposure = camera.properties?.exposure
    const start = camera.actions?.start_streaming
    expect(exposure && formFor(exposure, 'readproperty')).toBe('/camera/exposure')
    expect(exposure && formFor(exposure, 'writeproperty')).toBe('/camera/exposure')
    expect(start && formFor(start, 'invokeaction')).toBe('/camera/start_streaming')
    expect(start && formFor(start, 'queryaction')).toBe('/action_invocations/{id}')
    expect(formFor({ forms: [{ href: '/a', op: 'readproperty' }] }, 'readproperty')).toBe('/a')
    expect(start && formFor(start, 'readproperty')).toBeUndefined()
  })
})

describe('a path from a description', () => {
  it('is read, written and started at as the client does', async () => {
    const given = [answers.read, answers.written, answers.started]
    const { api, asked } = answering(() => given.shift() ?? answers.notFound)
    expect(await readAt(api, '/camera/exposure')).toBe(10)
    await writeAt(api, '/camera/exposure', 5)
    const started = await startAt(api, '/camera/start_streaming', {})
    expect(started.status).toBe('pending')
    expect(
      await Promise.all(
        asked.map(async (r) => [r.method, new URL(r.url).pathname, await r.text()]),
      ),
    ).toEqual([
      ['GET', '/camera/exposure', ''],
      ['PUT', '/camera/exposure', '5'],
      ['POST', '/camera/start_streaming', '{}'],
    ])
  })
})
