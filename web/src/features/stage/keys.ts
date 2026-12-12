/**
 * The stage's keys in the Control tab (P4.06b′): the arrows for x and y, Page Up and Page Down
 * for z, and Escape to halt. Not in a field, a list, a menu, a dialog, a toolbar (the rail is
 * one), a group of tabs or a slider, which have their own; not a key something else has taken
 * already, as the live view's overlays take the arrows; and not with Alt, Ctrl or ⌘. The arrows
 * move the stage's own axes, up +y; or, once the pixel size is calibrated, the pad takes them as
 * the image shows them (P4.06c″, `imageWay`).
 */
import type { Axis } from '../../api/stage'

/** A move along an axis, one way. */
export interface Way {
  axis: Axis
  sign: 1 | -1
}

const WAYS: Record<string, Way> = {
  ArrowLeft: { axis: 'x', sign: -1 },
  ArrowRight: { axis: 'x', sign: 1 },
  ArrowUp: { axis: 'y', sign: 1 },
  ArrowDown: { axis: 'y', sign: -1 },
  PageUp: { axis: 'z', sign: 1 },
  PageDown: { axis: 'z', sign: -1 },
}

/** Where a key is someone else's. */
export const THEIRS =
  'input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="listbox"], [role="menu"], [role="dialog"], [role="alertdialog"], [role="combobox"], [role="toolbar"], [role="tablist"], [role="slider"]'

/** What `event` asks of the stage: a way to move, a halt, or nothing. */
export function stageKey(
  event: Pick<
    KeyboardEvent,
    'key' | 'defaultPrevented' | 'altKey' | 'ctrlKey' | 'metaKey' | 'target'
  >,
): Way | 'halt' | undefined {
  if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return undefined
  if (event.target instanceof Element && event.target.closest(THEIRS) !== null) return undefined
  if (event.key === 'Escape') return 'halt'
  return WAYS[event.key]
}
