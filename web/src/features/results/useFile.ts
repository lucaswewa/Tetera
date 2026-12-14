// An artifact's file read as text (P4.10b′): a table's or a report's, read again as the file asked
// for changes, the read before it aborted; and why it couldn't be read.
import { onScopeDispose, ref, watch } from 'vue'
import type { Api } from '../../api/client'
import { datasetFile } from '../../api/media'

/** A file of a dataset's: the dataset, and its path there. */
export interface FileOf {
  readonly dataset: string
  readonly path: string
}

const why = (e: unknown) => (e instanceof Error ? e.message : String(e))

/** The text of the file `of` names, once read; and why it couldn't be. */
export function useFile(api: Api, of: () => FileOf | undefined) {
  const text = ref<string>()
  const unread = ref<string>()
  let reading: AbortController | undefined

  watch(
    () => {
      const now = of()
      return now === undefined ? undefined : `${now.dataset}/${now.path}`
    },
    () => {
      reading?.abort()
      text.value = undefined
      unread.value = undefined
      const now = of()
      if (now === undefined) return
      const stop = new AbortController()
      reading = stop
      datasetFile(api, now.dataset, now.path, { signal: stop.signal })
        .then((blob) => blob.text())
        .then(
          (read) => {
            if (!stop.signal.aborted) text.value = read
          },
          (e: unknown) => {
            if (!stop.signal.aborted) unread.value = why(e)
          },
        )
    },
    { immediate: true },
  )
  onScopeDispose(() => reading?.abort())

  return { text, unread }
}
