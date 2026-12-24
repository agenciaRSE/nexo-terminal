import { $ } from './dom.ts'

const fields = 'input,textarea,select,[contenteditable]'
const layers = 'dialog[open],.agent-menu'
// The assistant keeps the focus of its own controls, and so does the search bar.
const areas = '#assistant,#searchbar'

/** Keeps the keyboard in the terminal unless something else is using it. */
export function keepTyping(ready: () => boolean, focus: () => void) {
  function back() {
    const at = document.activeElement
    if (
      !ready() ||
      !document.hasFocus() ||
      $('#workspace').inert ||
      document.querySelector(layers) ||
      at?.matches(fields) ||
      !(document.getSelection()?.isCollapsed ?? true)
    )
      return
    focus()
  }
  window.addEventListener('focus', back)
  // Clicking an empty area or a button leaves the terminal without the keyboard,
  // even when that click is the one that selects the window. A click made with
  // the keyboard has no detail and keeps its focus.
  document.addEventListener(
    'click',
    (e) => {
      if (!e.detail || (e.target instanceof Element && e.target.closest(areas))) return
      // After the action of the button.
      window.setTimeout(back)
    },
    true,
  )
}
