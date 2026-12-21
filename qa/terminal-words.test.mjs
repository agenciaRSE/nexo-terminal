import { test } from 'node:test'
import assert from 'node:assert/strict'
import { TerminalWords, conptyInput } from '../ui/terminal-words.ts'

function session(editor, typed, cursor = typed.length, continuation = false) {
  const prompt =
    { claude: '❯\u00a0', codex: '› ', cmd: 'C:\\Users\\Me>', bash: '$ ', wsl: 'me@pc:~/src$ ' }[
      editor
    ] ?? '~ > '
  const marker = continuation ? '  ' : prompt
  let text = marker + typed
  let selected = ''
  const line = {
    getCell: (column) => ({
      getChars: () => text[column] ?? '',
      getWidth: () => 1,
      isInverse: () => editor === 'claude' && column === marker.length + cursor,
      isDim: () => false,
    }),
    translateToString: (trim, start = 0, end) => text.slice(start, end),
  }
  const term = {
    cols: 120,
    rows: 5,
    buffer: {
      active: {
        type: 'normal',
        baseY: 0,
        viewportY: 0,
        cursorY: editor === 'claude' ? 4 : 2,
        cursorX: marker.length + cursor,
        getLine: (row) => {
          if (row === 2) return line
          if (row === 1 && continuation)
            return {
              translateToString: () => prompt + 'primera línea',
              getCell: () => undefined,
            }
        },
      },
    },
    select: (start, row, count) => {
      assert.equal(row, 2)
      selected = text.slice(start, start + count)
    },
    clearSelection: () => (selected = ''),
    hasSelection: () => Boolean(selected),
    getSelection: () => selected,
  }
  const words = new TerminalWords(term)
  const key = (key, extra = {}) => words.key({ key, ctrlKey: true, ...extra }, editor)
  return {
    term,
    key,
    select: (key = 'ArrowLeft') => words.key({ key, ctrlKey: true, shiftKey: true }, editor),
    text: () => selected,
    replace: () => words.replace(editor),
    change: (value) => (text = value),
  }
}

test('Windows word selection extends and reverses without writing to the shell', () => {
  for (const client of ['claude', 'codex', 'cmd', 'bash', 'wsl']) {
    const s = session(client, 'una canción corta')
    assert.equal(s.key('ArrowLeft'), undefined)
    assert.equal(s.select(), '')
    assert.equal(s.text(), 'corta')
    s.select()
    assert.equal(s.text(), 'canción corta')
    s.select('ArrowRight')
    assert.equal(s.text(), 'corta')
    assert.equal(s.replace(), '\x7f'.repeat(5))
    assert.equal(s.replace(), '')
  }
})

test('forward selection can be removed or cancelled without deleting the prompt', () => {
  const s = session('claude', 'una dos tres', 4)
  s.select('ArrowRight')
  assert.equal(s.text(), 'dos ')
  assert.equal(s.key('Delete', { ctrlKey: false }), '\x1b[3~'.repeat(4))
  assert.equal(s.text(), '')
  const t = session('codex', 'hola', 0)
  t.select('ArrowRight')
  assert.equal(t.key('Escape', { ctrlKey: false }), '')
  assert.equal(t.text(), '')
  assert.equal(t.replace(), '')
})

test('continuation lines retain their indentation and never erase the preceding prompt', () => {
  for (const client of ['claude', 'codex']) {
    const s = session(client, 'línea dos', 9, true)
    s.select()
    assert.equal(s.text(), 'dos')
    s.select()
    assert.equal(s.text(), 'línea dos')
    assert.equal(s.replace(), '\x7f'.repeat(9))
  }
})

test('Readline shells use backward word deletion only at a visible prompt', () => {
  for (const client of ['bash', 'wsl']) {
    const s = session(client, 'uno dos')
    assert.equal(s.key('Backspace'), '\x17')
    s.change('running...')
    assert.equal(s.key('Backspace'), undefined)
    assert.equal(s.select(), undefined)
  }
})

test('Ctrl+Delete uses the editor word action and never types the displayed text', () => {
  assert.equal(session('claude', 'uno dos', 0).key('Delete'), '\x1bd')
  assert.equal(session('cmd', 'uno dos', 0).key('Delete'), '\x1b[3~'.repeat(4))
  for (const client of ['powershell', 'codex', 'bash', 'wsl']) {
    assert.equal(session(client, 'uno dos', 0).key('Delete'), undefined)
  }
})

test('a replaced prompt, IME, AltGr, plain copy and shell input remain untouched', () => {
  const s = session('claude', 'uno dos')
  for (const flags of [{ altKey: true }, { isComposing: true }, { metaKey: true }, { keyCode: 229 }])
    assert.equal(s.key('ArrowLeft', { shiftKey: true, ...flags }), undefined)
  assert.equal(s.key('c'), undefined)
  assert.equal(s.key('Backspace'), undefined)
  assert.equal(session('powershell', 'hola').select(), undefined)
  s.select()
  s.change('La sesión ha terminado')
  assert.equal(s.replace(), '')
})

test('Shift+Enter inserts one newline in each terminal editor without sending a bare Return', () => {
  const keys = (client, extra = {}) =>
    session(client, 'una línea').key('Enter', {
      ctrlKey: false,
      shiftKey: true,
      ...extra,
    })
  for (const client of ['claude', 'codex', 'antigravity', 'opencode', 'kimi', 'deepseek', 'warp']) {
    assert.equal(keys(client), '\x1b\r', client)
    assert.equal(keys(client, { shiftKey: false }), undefined)
    assert.equal(keys(client, { shiftKey: false, altKey: true }), undefined)
  }
  for (const shell of ['powershell', 'pwsh']) {
    assert.equal(keys(shell), '\x1b[13;28;13;1;16;1_\x1b[13;28;13;0;16;1_')
    assert.match(keys(shell, { code: 'NumpadEnter' }), /^\x1b\[13;28;13;1;272;1_/)
  }
  for (const shell of ['wsl', 'bash']) assert.equal(keys(shell), '\x16\n')
  for (const flags of [
    { isComposing: true },
    { keyCode: 229 },
    { metaKey: true },
    { altKey: true },
    { ctrlKey: true, altKey: true },
  ]) {
    assert.equal(keys('claude', flags), undefined)
  }
})

test('Shift+Enter replaces a valid selection and drops a stale one without erasing any new input', () => {
  const s = session('claude', 'una línea')
  s.select()
  assert.equal(s.key('Enter', { ctrlKey: false, shiftKey: true }), '\x7f'.repeat(5) + '\x1b\r')
  assert.equal(s.text(), '')
  const stale = session('codex', 'texto')
  stale.select()
  stale.change('› otra versión')
  assert.equal(stale.key('Enter', { ctrlKey: false, shiftKey: true }), '\x1b\r')
  assert.equal(stale.replace(), '')
})

test('ConPTY preserves dropped modifiers and xterm keeps its native navigation and scrolling', () => {
  const s = session('powershell', '')
  const shift = { ctrlKey: false, shiftKey: true }
  const alt = { ctrlKey: false, altKey: true }
  for (const [key, vk, sc, char] of [
    ['Backspace', 8, 14, 8],
    ['Escape', 27, 1, 27],
  ]) {
    assert.equal(
      s.key(key, shift),
      [1, 0].map((d) => '\x1b[' + [vk, sc, char, d, 16, 1].join(';') + '_').join(''),
    )
  }
  for (const [key, n] of [
    ['Insert', 2],
    ['PageUp', 5],
    ['PageDown', 6],
  ]) {
    assert.equal(s.key(key, alt), '\x1b[' + n + ';3~')
    assert.equal(s.key(key, { ...alt, shiftKey: true }), '\x1b[' + n + ';4~')
    assert.equal(s.key(key, shift), undefined)
  }
  for (const key of [
    'Tab',
    'ArrowLeft',
    'ArrowUp',
    'ArrowDown',
    'ArrowRight',
    'Home',
    'End',
    'Delete',
    'F2',
  ]) {
    assert.equal(s.key(key, shift), undefined)
    assert.equal(s.key(key, alt), undefined)
  }
  assert.equal(s.key('@', { altKey: true }), undefined)
})

test('after a Win32 input record Escape and Alt+Backspace are complete events, never VT prefixes', () => {
  assert.equal(conptyInput('\x1b'), '\x1b[27;1;27;1;0;1_\x1b[27;1;27;0;0;1_')
  assert.equal(conptyInput('\x1b\x7f'), '\x1b[8;14;8;1;2;1_\x1b[8;14;8;0;2;1_')
  for (const data of ['\x7f', '\x1b[3~', '\x1b[Z', '\x1b\r', '\x1bb', '\x1b[200~\x1b[201~', 'a']) {
    assert.equal(conptyInput(data), data)
  }
  const s = session('powershell', '')
  assert.equal(
    s.key('Backspace', { ctrlKey: false, altKey: true, shiftKey: true }),
    '\x1b[8;14;8;1;18;1_\x1b[8;14;8;0;18;1_',
  )
})
test('full-screen clients keep modified paging and multiline entry before detection', () => {
  const s = session('powershell', '')
  const shift = { ctrlKey: false, shiftKey: true }
  s.term.buffer.active.type = 'alternate'
  assert.equal(s.key('Enter', shift), '\x1b\r')
  assert.equal(s.key('PageUp', shift), '\x1b[5;2~')
  assert.equal(s.key('PageDown', shift), '\x1b[6;2~')
  s.term.buffer.active.type = 'normal'
  s.term.modes = { bracketedPasteMode: true }
  assert.equal(s.key('Enter', shift), '\x1b\r')
  assert.equal(s.key('PageUp', shift), undefined)
})

test('modified Return preserves PSReadLine insert-above and insert-below, including keypad Enter', () => {
  for (const editor of ['powershell', 'pwsh']) {
    const s = session(editor, 'x')
    assert.equal(s.key('Enter'), '\x1b[13;28;10;1;8;1_\x1b[13;28;10;0;8;1_')
    assert.equal(s.key('Enter', { shiftKey: true }), '\x1b[13;28;10;1;24;1_\x1b[13;28;10;0;24;1_')
    assert.match(s.key('Enter', { shiftKey: true, code: 'NumpadEnter' }), /;280;1_/)
    assert.match(s.key('Enter', { ctrlKey: false, shiftKey: true, altKey: true }), /;18;1_/)
    assert.equal(s.key('Enter', { ctrlKey: false }), undefined)
    assert.equal(s.key('Enter', { altKey: true }), undefined)
  }
  for (const client of ['claude', 'codex', 'antigravity', 'cmd']) {
    assert.equal(session(client, '').key('Enter'), undefined)
  }
})

test('Readline keeps later lines in the draft and discards the prompt on submission', () => {
  const shift = { ctrlKey: false, shiftKey: true }
  for (const editor of ['bash', 'wsl']) {
    const s = session(editor, 'primera')
    assert.equal(s.key('Enter', shift), '\x16\n')
    const b = s.term.buffer.active
    b.cursorY = 3
    assert.equal(s.key('Enter', shift), '\x16\n')
    b.cursorY = 4
    assert.equal(s.key('Enter', shift), '\x16\n')
    assert.equal(s.key('Enter', { ctrlKey: false }), undefined)
    assert.equal(s.key('Enter', shift), '\x1b\r')
    b.cursorY = 2
    b.type = 'alternate'
    assert.equal(s.key('Enter', shift), '\x1b\r')
  }
})
