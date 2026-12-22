import { dropIndex } from './logic.ts'

const THRESHOLD = 5
const EDGE = 36

// Reorder tabs with the pointer. The DOM stays untouched until the drop, so a
// click, the close button and touch scrolling keep their native behavior.
export function dragTabs(
  strip: HTMLElement,
  drop: (from: number, to: number) => void,
  vertical: () => boolean,
) {
  let stop: (() => void) | undefined
  strip.addEventListener('pointerdown', (down) => {
    if (down.button !== 0 || down.pointerType === 'touch' || !(down.target instanceof Element)) return
    const row = down.target.closest('.tab-name')?.closest<HTMLElement>('.tab')
    const rows = [...strip.querySelectorAll<HTMLElement>('.tab')]
    const from = row ? rows.indexOf(row) : -1
    if (!row || from < 0 || rows.length < 2) return
    stop?.()
    const focused = document.activeElement
    // In the sidebar the same math runs along the vertical axis.
    const side = vertical()
    const at = (e: PointerEvent) => (side ? e.clientY : e.clientX)
    const scrolled = () => (side ? strip.scrollTop : strip.scrollLeft)
    const boxes = rows.map((r) =>
      side ? { left: r.offsetTop, width: r.offsetHeight } : { left: r.offsetLeft, width: r.offsetWidth },
    )
    const last = boxes[boxes.length - 1]
    const min = boxes[0].left - boxes[from].left
    const max = last.left + last.width - boxes[from].left - boxes[from].width
    const scroll = scrolled()
    const listeners = new AbortController()
    let x = at(down)
    let to = from
    let dragging = false
    let frame = 0

    const place = () => {
      const dx = Math.min(max, Math.max(min, x - at(down) + scrolled() - scroll))
      to = dropIndex(boxes, from, dx)
      rows.forEach((r, i) => {
        const shift =
          i === from
            ? dx
            : i > from && i <= to
              ? -boxes[from].width
              : i < from && i >= to
                ? boxes[from].width
                : 0
        r.style.transform = shift ? `translate${side ? 'Y' : 'X'}(${shift}px)` : ''
      })
    }
    const autoScroll = () => {
      const view = strip.getBoundingClientRect()
      const [start, end] = side ? [view.top, view.bottom] : [view.left, view.right]
      const step = x < start + EDGE ? -8 : x > end - EDGE ? 8 : 0
      if (step) {
        const before = scrolled()
        strip.scrollBy({ [side ? 'top' : 'left']: step, behavior: 'instant' })
        if (scrolled() !== before) place()
      }
      frame = requestAnimationFrame(autoScroll)
    }
    const finish = () => {
      listeners.abort()
      cancelAnimationFrame(frame)
      strip.classList.remove('dragging')
      row.classList.remove('dragged')
      for (const r of rows) r.style.transform = ''
      stop = undefined
    }
    stop = finish

    const on = { signal: listeners.signal, capture: true }
    window.addEventListener(
      'pointermove',
      (e) => {
        if (e.pointerId !== down.pointerId) return
        x = at(e)
        if (!dragging) {
          if (Math.abs(x - at(down)) < THRESHOLD) return
          dragging = true
          // Capture also retargets the final click, so it can't select another tab.
          strip.setPointerCapture(down.pointerId)
          strip.classList.add('dragging')
          row.classList.add('dragged')
          frame = requestAnimationFrame(autoScroll)
        }
        place()
      },
      on,
    )
    window.addEventListener(
      'pointerup',
      (e) => {
        if (e.pointerId !== down.pointerId) return
        finish()
        if (dragging) drop(from, to)
      },
      on,
    )
    window.addEventListener('pointercancel', finish, on)
    window.addEventListener('blur', finish, { signal: listeners.signal })
    window.addEventListener(
      'keydown',
      (e) => {
        if (!dragging || e.key !== 'Escape') return
        e.preventDefault()
        e.stopImmediatePropagation()
        finish()
        // Pressing the tab took the focus away from the terminal.
        if (focused instanceof HTMLElement) focused.focus()
      },
      on,
    )
  })
  // Call before redrawing the strip: a session can open or end during a drag.
  return () => stop?.()
}
