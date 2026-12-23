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

// ConPTY accepts Win32 input records (VK, scan code, UTF-16, down, flags,
// repeat). Only use them for keys where classic VT loses the modifier.
function windowsKey(vk: number, scan: number, char: number, flags: number) {
  return [1, 0].map((down) => '\x1b[' + [vk, scan, char, down, flags, 1].join(';') + '_').join('')
}

// Once a Win32 record has been received, ConPTY keeps an incomplete escape
// sequence across writes. A lone Escape would turn the next key into Alt+key.
// Convert only individual key events, never rewrite pasted text or VT sequences.
export function conptyInput(data: string) {
  if (data === '\x1b') return windowsKey(27, 1, 27, 0)
  if (data === '\x1b\x7f') return windowsKey(8, 14, 8, 2)
  if (data === '\x1b\x1b') return windowsKey(27, 1, 27, 2)
  return data
}

// Keys that src/prompt.ps1 binds in PSReadLine. Only for a single typed character.
export function quoteKey(data: string) {
  const vk = data === '\x7f' ? 133 : data === "'" ? 134 : data === '"' ? 135 : 0
  return vk ? windowsKey(vk, 0, 0, 0) : data
}

export class TerminalWords {
  private term: Terminal
  private range?: Selection
  private readlineRow?: number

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

  // Readline only draws the prompt on the first row of a multiline edit.
  private atReadlinePrompt(editor: string) {
    const b = this.term.buffer.active
    if (b.type === 'alternate' || b.baseY !== b.viewportY) return false
    const row = b.baseY + b.cursorY
    const prefix = prompts.get(editor)!
    const matches = (at: number) => prefix.test(b.getLine(at)?.translateToString() ?? '')
    if (matches(row)) this.readlineRow = row
    const first = this.readlineRow
    return first !== undefined && first >= b.baseY && first <= row && matches(first)
  }

  // Undefined leaves the keystroke to xterm. An empty string changes only the highlight.
  key(e: KeyboardEvent, editor: string): string | undefined {
    if (e.metaKey || e.isComposing || e.keyCode === 229 || e.getModifierState?.('AltGraph')) return
    const { key, ctrlKey, shiftKey } = e
    const readline = editor === 'bash' || editor === 'wsl'
    if (
      !readline ||
      (key === 'Enter' && (!shiftKey || e.altKey || ctrlKey)) ||
      (ctrlKey && /^[cdjmz]$/i.test(key))
    )
      this.readlineRow = undefined
    const enter = (flags: number, char = 13) =>
      windowsKey(13, 28, char, flags | (e.code === 'NumpadEnter' ? 256 : 0))
    const powershell = editor === 'powershell' || editor === 'pwsh'
    if (e.altKey) {
      if (ctrlKey) return
      if (key === 'Enter' && shiftKey && (powershell || editor === 'program' || editor === 'cmd'))
        return enter(18)
      if (key === 'Backspace' && shiftKey) return windowsKey(8, 14, 8, 18)
      const code = key === 'Insert' ? 2 : key === 'PageUp' ? 5 : key === 'PageDown' ? 6 : 0
      if (code) return '\x1b[' + code + (shiftKey ? ';4~' : ';3~')
      return
    }
    // PSReadLine distinguishes InsertLineAbove and InsertLineBelow from
    // AcceptLine. Ctrl+Return carries LF in its native key event.
    if (key === 'Enter' && ctrlKey && powershell && this.term.buffer.active.type !== 'alternate')
      return enter(shiftKey ? 24 : 8, 10)
    if (key === 'Enter' && shiftKey && !ctrlKey) {
      const erase = this.replace(editor)
      // Readline's quoted insert works at the shell prompt. Never inject
      // Ctrl+V into a full-screen application running inside Bash or WSL.
      if (readline && this.atReadlinePrompt(editor)) return erase + '\x16\n'
      // Several TUIs translate a native Shift+Return back to a plain CR.
      // Use their Alt+Return binding even before the next process poll.
      if (
        this.term.modes?.bracketedPasteMode ||
        this.term.buffer.active.type === 'alternate' ||
        !['powershell', 'pwsh', 'cmd', 'program'].includes(editor)
      )
        return erase + '\x1b\r'
      return erase + enter(16)
    }
    if (this.range && this.term.hasSelection()) {
      if (key === 'Escape') {
        this.reset()
        this.term.clearSelection()
        return ''
      }
      if (key === 'Backspace' || key === 'Delete') return this.replace(editor)
    }
    if (shiftKey && !ctrlKey) {
      // The alternate buffer has no scrollback for xterm to page through.
      if (this.term.buffer.active.type === 'alternate') {
        if (key === 'PageUp') return '\x1b[5;2~'
        if (key === 'PageDown') return '\x1b[6;2~'
      }
      if (key === 'Backspace') return windowsKey(8, 14, 8, 16)
      if (key === 'Escape') return windowsKey(27, 1, 27, 16)
    }
    if (!prompts.has(editor)) return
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
