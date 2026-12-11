// The notices not yet read (P4.04b): those in the history raised since the panel last showed
// it. The Status Indicator counts them.
import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { useNotices } from '../../ui/notices'

export const useUnread = defineStore('unread', () => {
  const notices = useNotices()
  /** The newest notice read, by its number. */
  const read = ref(0)
  const unread = computed(() => notices.history.filter((notice) => notice.id > read.value).length)

  /** Every notice so far read. */
  function readAll() {
    read.value = notices.history[0]?.id ?? read.value
  }

  return { unread, readAll }
})
