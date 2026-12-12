// At most one call every so often (P4.05b′): a zoom, a drag or an ROI's move would tell the
// server something new with every frame. The first call runs at once; those within `every` ms
// of it are one call, made when that time is up, with whatever is wanted by then.

/** A call to `run`, throttled; `cancel` drops the one waiting. */
export interface Throttled {
  (): void
  cancel(): void
}

/** `run`, at once, then at most once every `every` ms, the last call never lost. */
export function throttled(run: () => void, every: number): Throttled {
  let timer: ReturnType<typeof setTimeout> | undefined
  let wanted = false
  const call = () => {
    if (timer !== undefined) {
      wanted = true
      return
    }
    run()
    timer = setTimeout(() => {
      timer = undefined
      if (wanted) {
        wanted = false
        call()
      }
    }, every)
  }
  const cancel = () => {
    clearTimeout(timer)
    timer = undefined
    wanted = false
  }
  return Object.assign(call, { cancel })
}
