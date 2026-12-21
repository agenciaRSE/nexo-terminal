type Entry = { text: string; caret: number }
type Step = -1 | 1

// A textarea can wrap a single paragraph across several visual lines.
// Measure only when an arrow might leave the editor. The probe never takes focus.
function atEdge(field: HTMLTextAreaElement, step: Step) {
  const text = field.value
  const caret = field.selectionStart
  const part = step < 0 ? text.slice(0, caret) : text.slice(caret)
  if (!part) return true
  if (part.includes('\n')) return false
  const probe = field.cloneNode(false) as HTMLTextAreaElement
  probe.removeAttribute('id')
  probe.removeAttribute('placeholder')
  probe.setAttribute('aria-hidden', 'true')
  Object.assign(probe.style, {
    position: 'fixed',
    visibility: 'hidden',
    top: '0',
    left: '0',
    border: '0',
    boxSizing: 'border-box',
    width: field.clientWidth + 'px',
    minHeight: '0',
    height: '0',
    overflow: 'hidden',
  })
  field.after(probe)
  try {
    probe.value = step < 0 ? '' : text
    const height = probe.scrollHeight
    probe.value = text.slice(0, caret)
    return probe.scrollHeight === height
  } finally {
    probe.remove()
  }
}

// Private to one composer. Neither attachments nor model replies are recalled.
// The conversation sent to a provider is managed separately.
export class PromptHistory {
  private sent: string[] = []
  private cursor = 0
  private drafts = new Map<number, Entry>()

  remember(text: string) {
    if (text && this.sent.at(-1) !== text) {
      this.sent.push(text)
      if (this.sent.length > 100) this.sent.shift()
    }
    this.reset()
  }

  reset() {
    this.cursor = this.sent.length
    this.drafts.clear()
  }

  clear() {
    this.sent = []
    this.reset()
  }

  move(step: Step, current: Entry, atBoundary: () => boolean): Entry | undefined {
    const end = this.sent.length
    let next = this.cursor + step
    if (next < 0 || next > end) return
    const { text, caret } = current
    // "Editar tarea" can open with the last submitted prompt already in place.
    if (this.cursor === end && text === this.sent[next] && next > 0) next--
    if (step > 0 && next === end - 1 && this.drafts.get(end)?.text === this.sent[next]) next++
    // Repeated arrows walk even long recalled messages. Moving the caret or
    // editing the text gives the native multiline editor priority again.
    const untouched = this.cursor < end && this.sent[this.cursor] === text && caret === text.length
    if (!untouched && !atBoundary()) return
    this.drafts.set(this.cursor, current)
    this.cursor = next
    const entry = this.drafts.get(next)
    if (next === end) this.reset()
    if (entry) return entry
    const value = this.sent[next]
    return { text: value, caret: value.length }
  }

  handle(event: KeyboardEvent, field: HTMLTextAreaElement) {
    if (
      (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') ||
      event.defaultPrevented ||
      event.isComposing ||
      event.keyCode === 229 ||
      event.ctrlKey ||
      event.metaKey ||
      event.shiftKey ||
      event.altKey ||
      field.disabled ||
      field.readOnly ||
      field.selectionStart !== field.selectionEnd
    )
      return
    const step = event.key === 'ArrowUp' ? -1 : 1
    // At the oldest entry, key repeat must not move the caret up inside
    // a recalled paragraph. Down should still return through the history.
    if (
      step < 0 &&
      this.cursor === 0 &&
      this.sent[0] === field.value &&
      field.selectionStart === field.value.length
    ) {
      event.preventDefault()
      return
    }
    const entry = this.move(step, { text: field.value, caret: field.selectionStart }, () =>
      atEdge(field, step),
    )
    if (!entry) return
    event.preventDefault()
    field.value = entry.text
    field.setSelectionRange(entry.caret, entry.caret)
    field.dispatchEvent(new Event('input', { bubbles: true }))
    if (entry.caret === entry.text.length) field.scrollTop = field.scrollHeight
  }
}
