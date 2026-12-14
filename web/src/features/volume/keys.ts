// The keys a view in 3D is turned and zoomed by (P4.10c, P4.10c″): the arrows turn it, ten
// degrees, or 45 with Shift; plus and minus zoom; 0 shows it whole again. The volume's and the
// surface's alike.

/** A view in 3D, as its keys and buttons steer it. */
export interface Steered {
  turn(across: number, up: number): void
  zoom(factor: number): void
  reset(): void
}

/** Steers `view` as `event`'s key says, if it says anything: the key's default then not done. */
export function steer(view: Steered | undefined, event: KeyboardEvent): void {
  if (view === undefined || event.ctrlKey || event.metaKey || event.altKey) return
  const step = event.shiftKey ? 45 : 10
  const turns: Record<string, [number, number]> = {
    ArrowLeft: [-step, 0],
    ArrowRight: [step, 0],
    ArrowUp: [0, step],
    ArrowDown: [0, -step],
  }
  const turn = turns[event.key]
  if (turn !== undefined) view.turn(...turn)
  else if (event.key === '+' || event.key === '=') view.zoom(1.25)
  else if (event.key === '-') view.zoom(0.8)
  else if (event.key === '0') view.reset()
  else return
  event.preventDefault()
}
