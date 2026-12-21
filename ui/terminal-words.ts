import type { Terminal } from '@xterm/xterm'

type Line = {
  row: number
  columns: number[]
  chars: string[]
  caret: number
}
type Selection = { line: Line; end: number }
const prompts = new Map([
  ['cmd', /^[a-z]:\\[^>]*>/i],
  ['bash', /^\$ /],
  ['wsl', /^(?:[\w.-]+@[\w.-]+:[^$]*)?\$ /],
  ['claude', /^❯[ \u00a0]/],
  ['codex', /^› /],
])

// Only edit the visible input row of a known editor. Never infer the
// application from a window title, or send text read from the screen.
function input(term: Terminal, editor: string): Line | undefined {
  const b = term.buffer.active
  const prefix = prompts.get(editor)
  if (!prefix || b.baseY !== b.viewportY) return
  const claude = editor === 'claude'
  const first = claude || editor === 'codex' ? b.baseY : b.baseY + b.cursorY
  const last = claude ? b.baseY + term.rows - 1 : b.baseY + b.cursorY
  let prompt = 0
  for (let row = first; row <= last; row++) {
    const line = b.getLine(row)
    if (!line) continue
    const text = line.translateToString(true)
    // Both clients indent continuation rows by two cells. Claude separates
    // the prompt and the text with a non-breaking space.
    const marker = prefix.exec(text)?.[0]
    if (marker) prompt = marker.length
    else if (text && !text.startsWith('  ')) prompt = 0
    if (!prompt || (!claude && row !== last)) continue
    if (editor === 'codex' && line.getCell(prompt)?.isDim()) return
    const chars: string[] = []
    const columns: number[] = []
    let caret = -1
    let x = 0
    let start = prompt
    for (; x < term.cols; ) {
      const cell = line.getCell(x)
      if (!cell) break
      const char = cell.getChars() || ' '
      if (start > 0) start -= char.length
      else {
        // Claude draws its own caret with inverse video, independently of
        // the cursor used by ConPTY to paint the rest of the interface.
        if (claude ? cell.isInverse() : x === b.cursorX) caret = chars.length
        columns.push(x)
        chars.push(char)
      }
      x += Math.max(1, cell.getWidth())
    }
    if (caret < 0) continue
    columns.push(x)
    while (chars.length > caret && chars.at(-1) === ' ') chars.pop()
    return { row, columns, chars, caret }
  }
}

function category(s: string) {
  return /^\s/u.test(s) ? 0 : /^[\p{L}\p{N}_]/u.test(s) ? 1 : 2
}

function step(chars: string[], at: number, left: boolean, word: boolean) {
  if (!word) return left ? Math.max(at - 1, 0) : Math.min(at + 1, chars.length)
  if (left) {
    while (at && !category(chars[at - 1])) at--
    const kind = at && category(chars[at - 1])
    while (at && category(chars[at - 1]) === kind) at--
  } else {
    if (at === chars.length) return at
    const kind = category(chars[at])
    while (at < chars.length && category(chars[at]) === kind) at++
    while (at < chars.length && !category(chars[at])) at++
  }
  return at
}

const del = '\x1b[3~'

export class TerminalWords {
  private term: Terminal
  private range?: Selection

  constructor(term: Terminal) {
    this.term = term
  }

  reset() {
    this.range = undefined
  }

  private same(current?: Line) {
    const before = this.range?.line
    return (
      before &&
      current &&
      current.row === before.row &&
      current.caret === before.caret &&
      current.columns[current.caret] === before.columns[before.caret] &&
      current.chars.join('') === before.chars.join('')
    )
  }

  replace(editor: string) {
    if (!this.range) return ''
    const { end, line } = this.range
    const valid = this.same(input(this.term, editor))
    this.reset()
    this.term.clearSelection()
    if (!valid) return ''
    return end < line.caret ? '\x7f'.repeat(line.caret - end) : del.repeat(end - line.caret)
  }

  // Undefined leaves the keystroke to xterm. An empty string changes only the highlight.
  key(e: KeyboardEvent, editor: string): string | undefined {
    if (e.altKey || e.metaKey || e.isComposing || e.keyCode === 229) return
    if (!prompts.has(editor)) return
    const { key, ctrlKey, shiftKey } = e
    if (this.range && this.term.hasSelection()) {
      if (key === 'Escape') {
        this.reset()
        this.term.clearSelection()
        return ''
      }
      if (key === 'Backspace' || key === 'Delete') return this.replace(editor)
    }
    const readline = editor === 'bash' || editor === 'wsl'
    if (ctrlKey && !shiftKey && key === 'Backspace' && readline) {
      if (input(this.term, editor)) return '\x17'
      return
    }
    if (ctrlKey && !shiftKey && key === 'Delete' && (editor === 'cmd' || editor === 'claude')) {
      const line = input(this.term, editor)
      if (!line) return
      if (editor === 'claude') return '\x1bd'
      return del.repeat(step(line.chars, line.caret, false, true) - line.caret)
    }
    if (!shiftKey || !['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(key)) return
    const line = input(this.term, editor)
    if (!line) return
    const at = this.term.hasSelection() && this.same(line) ? this.range!.end : line.caret
    const end =
      key === 'Home'
        ? 0
        : key === 'End'
          ? line.chars.length
          : step(line.chars, at, key === 'ArrowLeft', ctrlKey)
    if (end === line.caret) {
      this.reset()
      this.term.clearSelection()
    } else {
      this.range = { line, end }
      const a = line.columns[line.caret]
      const b = line.columns[end]
      this.term.select(Math.min(a, b), line.row, Math.abs(a - b))
    }
    return ''
  }
}
