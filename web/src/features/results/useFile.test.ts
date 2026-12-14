import { flushPromises } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { effectScope, nextTick, ref } from 'vue'
import { answering, response, silent, type Recorded } from '../../../test/fetch'
import { useFile, type FileOf } from './useFile'

const TABLE: FileOf = { dataset: 'kidney', path: 'artifacts/t/table.csv' }
const REPORT: FileOf = { dataset: 'kidney', path: 'artifacts/r/report.md' }
const text = (body: string): Recorded => ({ status: 200, type: 'text/plain', body })

/** `useFile` in a scope of its own, of the file `of` names. */
function reading(answer: (request: Request) => Recorded | Promise<Response>, first?: FileOf) {
  const { api, asked } = answering(answer)
  const of = ref<FileOf | undefined>(first)
  const scope = effectScope()
  const file = scope.run(() => useFile(api, () => of.value))!
  return { file, of, asked, scope }
}
const byPath = (request: Request) =>
  text(new URL(request.url).pathname.endsWith('table.csv') ? 'a,b\r\n' : '# Found')

describe('a file read', () => {
  it('is its text, read from the dataset’s files at once', async () => {
    const { file, asked } = reading(byPath, TABLE)
    expect(file.text.value).toBeUndefined()
    await flushPromises()
    expect(file.text.value).toBe('a,b\r\n')
    expect(new URL(asked[0]!.url).pathname).toBe(
      '/api/v1/datasets/kidney/files/artifacts/t/table.csv',
    )
  })

  it('is read again as the file asked for changes, and is none for none', async () => {
    const { file, of, asked } = reading(byPath, TABLE)
    await flushPromises()
    of.value = { ...REPORT }
    await nextTick()
    // The table's no longer, while the report is read.
    expect(file.text.value).toBeUndefined()
    await flushPromises()
    expect(file.text.value).toBe('# Found')
    // The same file, asked for again: not read again.
    of.value = { ...REPORT }
    await flushPromises()
    expect(asked).toHaveLength(2)
    of.value = undefined
    await flushPromises()
    expect(file.text.value).toBeUndefined()
    expect(asked).toHaveLength(2)
  })

  it('stops the read before it, whose text comes too late to be shown', async () => {
    let late: (one: Response) => void = () => undefined
    const { file, of, asked } = reading(
      (request) =>
        request.url.endsWith('table.csv')
          ? new Promise<Response>((resolve) => (late = resolve))
          : text('# Found'),
      TABLE,
    )
    await flushPromises()
    of.value = REPORT
    await flushPromises()
    expect(asked[0]!.signal.aborted).toBe(true)
    late(response(text('a,b\r\n')))
    await flushPromises()
    expect(file.text.value).toBe('# Found')
  })

  it('says why it couldn’t be read, until another is asked for', async () => {
    const { file, of } = reading(
      () => ({
        status: 404,
        type: 'text/plain; charset=utf-8',
        body: 'dataset kidney has no file "artifacts/x/gone"',
      }),
      TABLE,
    )
    await flushPromises()
    expect(file.unread.value).toBe('dataset kidney has no file "artifacts/x/gone"')
    expect(file.text.value).toBeUndefined()
    of.value = undefined
    await flushPromises()
    expect(file.unread.value).toBeUndefined()
  })

  it('doesn’t say why one let go failed', async () => {
    let fail: (why: Error) => void = () => undefined
    const { file, of } = reading(
      (request) =>
        request.url.endsWith('table.csv')
          ? new Promise<Response>((_, reject) => (fail = reject))
          : silent(request),
      TABLE,
    )
    await flushPromises()
    of.value = REPORT
    await flushPromises()
    fail(new Error('refused'))
    await flushPromises()
    expect(file.unread.value).toBeUndefined()
  })

  it('stops being read as the page goes', async () => {
    const { scope, asked } = reading(silent, TABLE)
    await flushPromises()
    scope.stop()
    expect(asked[0]!.signal.aborted).toBe(true)
  })
})
