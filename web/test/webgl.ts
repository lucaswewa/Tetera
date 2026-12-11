// WebGL2 by hand (P4.05a′): a context whose every call is kept, each constant its own name, each
// object it makes numbered; and its canvas, whose context the test loses and gives back.

/** A call to the context: its name and arguments. */
export type GlCall = [name: string, args: unknown[]]

/** What a `create…` call makes: its kind, and its number among all made. */
export interface Made {
  kind: string
  made: number
}

/** A WebGL2 context on `canvas`, as the renderer uses one. */
export function fakeGl(canvas: HTMLCanvasElement = document.createElement('canvas')) {
  const calls: GlCall[] = []
  const state = { lost: false, compiles: true, links: true, made: 0 }
  const answers: Record<string, () => unknown> = {
    isContextLost: () => state.lost,
    getShaderParameter: () => state.compiles,
    getShaderInfoLog: () => 'ERROR: 0:3: a fault',
    getProgramParameter: () => state.links,
    getProgramInfoLog: () => 'the varyings differ',
    getAttribLocation: () => 3,
  }
  const gl = new Proxy({} as WebGL2RenderingContext, {
    get(_, name) {
      if (name === 'canvas') return canvas
      if (typeof name !== 'string') return undefined
      if (/^[A-Z][A-Z\d_]*$/.test(name)) return name
      return (...args: unknown[]) => {
        calls.push([name, args])
        if (name.startsWith('create')) {
          state.made += 1
          return { kind: name.slice('create'.length), made: state.made } satisfies Made
        }
        return answers[name]?.()
      }
    },
  })
  /** The arguments of each call named `name`, in order. */
  const called = (name: string) => calls.filter(([n]) => n === name).map(([, args]) => args)
  /** The names of the calls since the `from`th. */
  const names = (from = 0) => calls.slice(from).map(([n]) => n)
  /** The context lost, as the browser says it: the event, to see whether it was kept. */
  const lose = () => {
    state.lost = true
    const event = new Event('webglcontextlost', { cancelable: true })
    canvas.dispatchEvent(event)
    return event
  }
  /** The context given back, empty. */
  const restore = () => {
    state.lost = false
    canvas.dispatchEvent(new Event('webglcontextrestored'))
  }
  return { gl, canvas, calls, state, called, names, lose, restore }
}
