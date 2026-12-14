// A volume's voxels for drawing (P4.10c): one brick at the level that fits the view, its own
// samples; kept by the page, so it isn't read again; and a read given up, given up at the server.
import { describe, expect, it } from 'vitest'
import { answering, silent } from '../../../test/fetch'
import { encoded, headerOf, META, samplesOf } from '../../../test/volume'
import type { Voxels } from '../../api/media'
import { Kept } from './cache'
import { kept, readVolume } from './read'

/** An API that answers each brick with the whole volume at the level its voxels hold. */
function server() {
  return answering(async (request) => {
    const query = new URL(request.url).searchParams
    const voxels = Number(query.get('voxels'))
    const level = META.levels.findIndex(({ size: [w, h, d] }) => w * h * d <= voxels)
    return new Response(encoded(headerOf(META, level), samplesOf(META, level)))
  })
}

describe("a volume's voxels", () => {
  it('are read as one brick of the whole, at the level that fits the view, as they are', async () => {
    const { api, asked } = server()
    const into = new Kept<Voxels>()
    const read = await readVolume(api, META, 40, new AbortController().signal, into)
    expect(read.level).toBe(1)
    expect(read.voxels.header.size).toEqual([32, 24, 16])
    expect([...read.voxels.samples.slice(0, 3)]).toEqual([0, 1, 2])
    const url = new URL(asked[0]!.url)
    expect([asked.length, url.pathname, url.search]).toEqual([
      1,
      '/api/v1/volume/stack/brick',
      `?voxels=${32 * 24 * 16}&raw=true`,
    ])
  })

  it('are kept, so a volume read again at the same level is not asked for again', async () => {
    const { api, asked } = server()
    const into = new Kept<Voxels>()
    const signal = new AbortController().signal
    const first = await readVolume(api, META, 40, signal, into)
    expect(into.used).toBe(32 * 24 * 16 * 2)
    const again = await readVolume(api, META, 33, signal, into)
    expect(again.voxels).toBe(first.voxels)
    expect(asked).toHaveLength(1)
    // A view that takes another level is another brick.
    const finer = await readVolume(api, META, 64, signal, into)
    expect([finer.level, asked.length, into.size]).toEqual([0, 2, 2])
  })

  it("are another volume's when its id is", async () => {
    const { api, asked } = server()
    const into = new Kept<Voxels>()
    const signal = new AbortController().signal
    await readVolume(api, META, 40, signal, into)
    await readVolume(api, { ...META, id: 'other' }, 40, signal, into)
    expect(asked.map((r) => new URL(r.url).pathname)).toEqual([
      '/api/v1/volume/stack/brick',
      '/api/v1/volume/other/brick',
    ])
  })

  it('are given up at the server when the read is', async () => {
    const { api, asked } = answering(silent)
    const stop = new AbortController()
    const into = new Kept<Voxels>()
    const reading = readVolume(api, META, 40, stop.signal, into)
    stop.abort()
    await expect(reading).rejects.toThrow()
    expect(asked[0]!.signal.aborted).toBe(true)
    expect(into.size).toBe(0)
  })

  it("are kept by the page's own, by default, of 256 MiB", () => {
    expect(kept.budget).toBe(256 * 2 ** 20)
  })
})
