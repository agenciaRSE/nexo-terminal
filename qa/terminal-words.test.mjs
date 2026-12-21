import { test } from 'node:test'
import assert from 'node:assert/strict'
import { TerminalWords } from '../ui/terminal-words.ts'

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
