// The stage's keys (P4.06b′): the arrows for x and y, up being +y, Page Up and Page Down for z,
// and Escape to halt; none with Alt, Ctrl or ⌘, none already taken, and none in a field, a list,
// a menu, a dialog, a toolbar, a group of tabs or a slider.
import { afterEach, describe, expect, it } from 'vitest'
import { stageKey } from './keys'

afterEach(() => {
  document.body.innerHTML = ''
})

/** A key pressed on `target`, the body unless given. */
function key(name: string, init: KeyboardEventInit = {}, target: Element = document.body) {
  const event = new KeyboardEvent('keydown', {
    key: name,
    bubbles: true,
    cancelable: true,
    ...init,
  })
  let asked: ReturnType<typeof stageKey>
  const listen = (e: Event) => (asked = stageKey(e as KeyboardEvent))
  window.addEventListener('keydown', listen)
  target.dispatchEvent(event)
  window.removeEventListener('keydown', listen)
  return asked
}

describe("the stage's keys", () => {
  it('move x by the side arrows, y by the others, up being +y, and z by Page Up and Down', () => {
    expect(key('ArrowLeft')).toEqual({ axis: 'x', sign: -1 })
    expect(key('ArrowRight')).toEqual({ axis: 'x', sign: 1 })
    expect(key('ArrowUp')).toEqual({ axis: 'y', sign: 1 })
    expect(key('ArrowDown')).toEqual({ axis: 'y', sign: -1 })
    expect(key('PageUp')).toEqual({ axis: 'z', sign: 1 })
    expect(key('PageDown')).toEqual({ axis: 'z', sign: -1 })
  })

  it('halt on Escape, and ask nothing of any other key', () => {
    expect(key('Escape')).toBe('halt')
    for (const other of ['Enter', ' ', 'Home', 'End', 'a', '1', '+', 'Tab'])
      expect(key(other), other).toBeUndefined()
  })

  it('ask nothing with Alt, Ctrl or ⌘, or once something else has taken the key', () => {
    for (const held of ['altKey', 'ctrlKey', 'metaKey'])
      expect(key('ArrowLeft', { [held]: true }), held).toBeUndefined()
    expect(key('ArrowLeft', { shiftKey: true }), 'Shift is let be').toEqual({ axis: 'x', sign: -1 })
    const taken = document.createElement('div')
    document.body.append(taken)
    taken.addEventListener('keydown', (e) => e.preventDefault())
    expect(key('ArrowLeft', {}, taken)).toBeUndefined()
    expect(key('Escape', {}, taken)).toBeUndefined()
  })

  it('ask nothing in a field, a list, a menu, a dialog, a toolbar, tabs or a slider', () => {
    document.body.innerHTML = `
      <input data-in><textarea data-in></textarea><select data-in></select>
      <div contenteditable="true" data-in></div>
      <div role="listbox"><span data-in></span></div>
      <div role="menu"><span data-in></span></div>
      <div role="dialog"><button data-in></button></div>
      <div role="alertdialog"><button data-in></button></div>
      <div role="combobox" data-in></div>
      <div role="toolbar"><button data-in></button></div>
      <div role="tablist"><button data-in></button></div>
      <div role="slider" data-in></div>`
    for (const inside of document.querySelectorAll('[data-in]')) {
      expect(key('ArrowLeft', {}, inside), inside.outerHTML).toBeUndefined()
      expect(key('Escape', {}, inside), inside.outerHTML).toBeUndefined()
    }
  })

  it("are the stage's on a button, and on what is no longer editable", () => {
    document.body.innerHTML = `<button data-on></button><div contenteditable="false" data-on></div>`
    for (const on of document.querySelectorAll('[data-on]'))
      expect(key('PageUp', {}, on), on.outerHTML).toEqual({ axis: 'z', sign: 1 })
  })
})
