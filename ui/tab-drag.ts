import { dropIndex } from './logic.ts'

const THRESHOLD = 5
const EDGE = 36

// Reorder tabs with the pointer. The DOM stays untouched until the drop, so a
// click, the close button and touch scrolling keep their native behavior.
export function dragTabs(strip: HTMLElement, drop: (from: number, to: number) => void) {
  let stop: (() => void) | undefined
  strip.addEventListener('pointerdown', (down) => {
    if (down.button !== 0 || down.pointerType === 'touch' || !(down.target instanceof Element)) return
    const row = down.target.closest('.tab-name')?.closest<HTMLElement>('.tab')
    const rows = [...strip.querySelectorAll<HTMLElement>('.tab')]
    const from = row ? rows.indexOf(row) : -1
    if (!row || from < 0 || rows.length < 2) return
    stop?.()
    const focused = document.activeElement
    const boxes = rows.map((r) => ({ left: r.offsetLeft, width: r.offsetWidth }))
    const last = boxes[boxes.length - 1]
    const min = boxes[0].left - boxes[from].left
    const max = last.left + last.width - boxes[from].left - boxes[from].width
    const scroll = strip.scrollLeft
    const listeners = new AbortController()
    let x = down.clientX
    let to = from
    let dragging = false
    let frame = 0

    const place = () => {
      const dx = Math.min(max, Math.max(min, x - down.clientX + strip.scrollLeft - scroll))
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
        r.style.transform = shift ? `translateX(${shift}px)` : ''
      })
    }
    const autoScroll = () => {
      const view = strip.getBoundingClientRect()
      const step = x < view.left + EDGE ? -8 : x > view.right - EDGE ? 8 : 0
      if (step) {
        const before = strip.scrollLeft
        strip.scrollBy({ left: step, behavior: 'instant' })
        if (strip.scrollLeft !== before) place()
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
        x = e.clientX
        if (!dragging) {
          if (Math.abs(x - down.clientX) < THRESHOLD) return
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
