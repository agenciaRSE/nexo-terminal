import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  readRows,
  parsePrompt,
  safeCommand,
  folderCommand,
  addFolder,
  readFolders,
  splitFolder,
  emptyPrompt,
  inheritedFolder,
  projectPlaces,
  menuStep,
  hasBreaks,
  parseAnswer,
  limitUtf8,
  formatTime,
  formatTokens,
  historyFor,
  readSettings,
  resumeCommand,
  orderCommand,
  shortcut,
  queryMatch,
  orderGroups,
  rankValue,
  formatModel,
  inactiveProviders,
  paneTitle,
  terminalSpacing,
  tabCaption,
  moveItem,
  dropIndex,
  asksInTitle,
  tabMark,
  imagePasteKey,
  terminalMessage,
  bridgeOffer,
} from '../ui/logic.ts'
import { Inbox } from '../ui/inbox.ts'
import { describeFault } from '../ui/faults.ts'

test('offers the last place and the parents of the folders in use for a project', () => {
  const home = 'C:\\Users\\ana'
  assert.deepEqual(projectPlaces('D:\\Webs', 'C:\\dev\\uno', ['c:\\DEV\\dos', home + '\\Docs'], home), [
    'D:\\Webs',
    'C:\\dev',
    'C:\\dev\\uno',
    home,
  ])
  assert.deepEqual(projectPlaces('', home, ['C:\\'], home), [home])
  assert.deepEqual(projectPlaces('', 'HKLM:\\SOFTWARE', [], home), [home])
})
test('keeps the last folders once each, without reordering the restored ones', () => {
  let list = addFolder([], 'C:\\dev\\uno')
  list = addFolder(list, 'C:\\dev\\dos')
  assert.deepEqual(addFolder(list, 'c:\\DEV\\uno\\'), ['c:\\DEV\\uno\\', 'C:\\dev\\dos'])
  assert.deepEqual(addFolder(list, 'C:\\dev\\uno', true), list)
  assert.deepEqual(addFolder(list, 'D:\\', true), [...list, 'D:\\'])
  for (const path of ['', '~', '..\\x', '/home/a', 'HKCU:\\Software', '\\\\.\\pipe\\x', 'C:\\a\nb'])
    assert.equal(addFolder(list, path), list)
  for (let i = 0; i < 40; i++) list = addFolder(list, 'C:\\n\\' + i)
  assert.equal(list.length, 30)
  assert.equal(list[0], 'C:\\n\\39')
  assert.deepEqual(readFolders(JSON.stringify(list)), list)
  for (const raw of [null, '', '{', '{}', '[1,null]']) assert.deepEqual(readFolders(raw), [])
  assert.equal(shortcut({ ctrlKey: true, shiftKey: true, altKey: false, key: 'O' }), 'folders')
})

test('shows the name of a folder apart from its location', () => {
  assert.deepEqual(splitFolder('C:\\dev\\nexo'), { parent: 'C:\\dev', leaf: 'nexo' })
  assert.deepEqual(splitFolder('C:\\dev'), { parent: 'C:\\', leaf: 'dev' })
  assert.deepEqual(splitFolder('C:\\'), { parent: '', leaf: 'C:\\' })
  assert.deepEqual(splitFolder('\\\\nas\\web'), { parent: '', leaf: '\\\\nas\\web' })
  assert.deepEqual(splitFolder('\\\\nas\\web\\a'), { parent: '\\\\nas\\web', leaf: 'a' })
})

test('lists absent sources without inventing calls and skips unmeasured latency', () => {
  const active = [{ name: 'codex' }, { name: 'local' }, { name: 'antigravity' }]
  assert.deepEqual(inactiveProviders(active), [
    'claude',
    'opencode',
    'kimi',
    'deepseek',
    'warp',
    'ollama',
  ])
  assert.equal(rankValue({ ok: 1, timed: 0, meanMs: 0 }, 'meanMs'), null)
  assert.equal(rankValue({ ok: 3, timed: 2, meanMs: 850 }, 'meanMs'), 850)
})

test('parses only valid Nexo shell markers with Unicode paths and commands', () => {
  const base = (s) => Buffer.from(s).toString('base64')
  const s = `NEXO;${base('C:\\pruébá')};1;154;${base("dir '日本'")}`
  assert.deepEqual(parsePrompt(s), {
    cwd: 'C:\\pruébá',
    error: true,
    duration: 154,
    command: "dir '日本'",
  })
  for (const bad of [
    'Title',
    'NEXO;*;0;0;',
    'NEXO;YQ==;2;43;',
    'NEXO;YQ==;1;bad;',
    'NEXO;YQ==;0;0;'.repeat(13),
  ]) {
    assert.equal(parsePrompt(bad), null)
  }
})
test('untrusted command suggestions cannot append Enter or input control sequences', () => {
  assert.equal(safeCommand('  Get-ChildItem  '), 'Get-ChildItem')
  for (const s of [
    'echo a\rshutdown',
    'echo \x1b[A',
    'a\nb',
    '\x03cat',
    'ab\tcd',
    '  ',
    'x'.repeat(9000),
    'a\u202eb',
  ]) {
    assert.equal(safeCommand(s), null)
  }
  assert.equal(hasBreaks('a\r'), true)
  assert.equal(hasBreaks('echo hi'), false)
})
test('answer segments keep markup as plain text and separate runnable code', () => {
  const fence = String.fromCharCode(96).repeat(3)
  const input =
    'Usa <img onerror=alert()>\n' + fence + 'powershell\nGet-Date\n' + fence + '\nLuego comprueba.'
  const blocks = parseAnswer(input)
  assert.equal(blocks[0].text, 'Usa <img onerror=alert()>')
  assert.deepEqual(blocks[1], { kind: 'code', lang: 'powershell', text: 'Get-Date' })
  assert.equal(blocks[2].text, 'Luego comprueba.')
  assert.equal(parseAnswer(fence + 'ps\nincompleto')[0].kind, 'text')
})
test('limits context without splitting emoji and prefers recent complete turns', () => {
  assert.equal(limitUtf8('👍abc', 4), '👍')
  assert.equal(limitUtf8('👍abc', 3), '')
  assert.equal(limitUtf8('áéí', 5), 'áé')
  const long = { question: 'test', answer: 'p'.repeat(32000) }
  const last = { question: 'segunda', answer: 'a'.repeat(2000) }
  assert.deepEqual(historyFor([long, last]), [last])
  assert.equal(historyFor(Array(8).fill(last)).length, 6)
})
test('long command blocks retain the tail and mark partial output without cutting Unicode', () => {
  let reads = 0
  const get = (i) => {
    reads++
    return { isWrapped: false, translateToString: () => (i === 11999 ? 'última línea 👋' : 'fila ' + i) }
  }
  const out = readRows(get, 0, 11999)
  assert.equal(out.partial, true)
  assert.equal(reads, 300)
  assert.ok(out.text.endsWith('última línea 👋'))
  assert.ok(!out.text.includes('fila 1\n'))
  assert.deepEqual(readRows(get, 2, 2), { text: 'fila 2', partial: false })
  const huge = readRows(
    () => ({ isWrapped: true, translateToString: () => '👋'.repeat(400) }),
    0,
    100,
    203,
  )
  assert.equal(huge.partial, true)
  assert.equal(huge.text, '👋'.repeat(50))
  const wrapped = readRows((i) => ({ isWrapped: i === 1, translateToString: () => String(i) }), 0, 2)
  assert.equal(wrapped.text, '01\n2')
})
test('keeps new CLI and local provider restrictions across restarts', () => {
  for (const provider of ['antigravity', 'opencode', 'kimi', 'deepseek', 'warp', 'local', 'ollama']) {
    assert.equal(readSettings(JSON.stringify({ provider })).provider, provider)
  }
  for (const provider of ['__proto__', 'toString', 'unknown', 1]) {
    assert.equal(readSettings(JSON.stringify({ provider })).provider, null)
  }
})

test('restores typed preferences and rejects outdated settings', () => {
  const prefs = readSettings(
    JSON.stringify({
      fontSize: 99999,
      strategy: 'fast',
      renderer: 'bad',
      panel: true,
      shell: 'cmd',
      startupFolder: 'C:\\dev',
    }),
  )
  assert.equal(prefs.strategy, 'fast')
  assert.equal(prefs.fontSize, 14)
  assert.equal(prefs.renderer, 'auto')
  assert.equal(prefs.screenReader, false)
  assert.equal(readSettings('{"screenReader":true}').screenReader, true)
  assert.equal(prefs.shell, 'cmd')
  assert.equal(prefs.startupFolder, 'C:\\dev')
  assert.equal(readSettings('bad-json').panel, true)
  assert.equal(readSettings('{"provider":"ollama"}').provider, 'ollama')
})
test('labels missing values honestly', () => {
  assert.equal(formatTime(420), '420 ms')
  assert.equal(formatTime(7200), '7,2 s')
  assert.equal(formatTime(0), '0 ms')
  assert.equal(formatTokens(null), '—')
  assert.match(formatTokens(100000), /100/)
  assert.equal(formatModel('claude-haiku-5-5'), 'Claude Haiku 5.5')
  assert.equal(formatModel('claude-sonnet-4-7-20260101'), 'Claude Sonnet 4.7 · 20260101')
  assert.equal(formatModel('lab:0.5b'), 'lab:0.5b')
  assert.equal(formatModel('gpt-6-luna'), 'GPT-6-luna')
  assert.equal(formatModel('gguf/Qwen4-35B'), 'Qwen4-35B')
  assert.equal(formatModel('1234/test/model'), 'test/model · puerto 1234')
  assert.equal(formatModel('opencode/model'), 'opencode/model')
})
test('model rankings compare the selected metric and put unreported values last', () => {
  const rows = [
    {
      name: 'a',
      stats: {
        calls: 8,
        errors: 1,
        ok: 7,
        timed: 7,
        meanMs: 2100,
        measured: 7,
        tokens: 800,
        billed: 0,
        usd: 0,
        rated: 2,
        helpful: 1,
      },
    },
    {
      name: 'b',
      stats: {
        calls: 5,
        errors: 5,
        ok: 0,
        timed: 0,
        meanMs: 0,
        measured: 0,
        tokens: 0,
        billed: 1,
        usd: 0,
        rated: 0,
        helpful: 0,
      },
    },
    {
      name: 'c',
      stats: {
        calls: 3,
        errors: 0,
        ok: 3,
        timed: 3,
        meanMs: 400,
        measured: 3,
        tokens: 1600,
        billed: 2,
        usd: 0.12,
        rated: 3,
        helpful: 3,
      },
    },
  ]
  const names = (by) =>
    orderGroups(rows, by)
      .map((r) => r.name)
      .join('')
  assert.equal(names('calls'), 'abc')
  assert.equal(names('tokens'), 'cab')
  assert.equal(names('meanMs'), 'cab')
  assert.equal(names('errors'), 'bac')
  assert.equal(names('usd'), 'cba')
  assert.equal(names('helpful'), 'cab')
  assert.equal(rankValue(rows[0].stats, 'usd'), null)
  assert.equal(rankValue(rows[1].stats, 'usd'), 0)
  assert.equal(rankValue(rows[0].stats, 'helpful'), 0.5)
  assert.equal(rankValue(rows[1].stats, 'meanMs'), null)
  assert.deepEqual(
    rows.map((r) => r.name),
    ['a', 'b', 'c'],
  )
})
test('Ctrl+C stays with the terminal, shortcuts match only explicit combinations', () => {
  assert.equal(shortcut({ ctrlKey: true, key: 'c' }), null)
  assert.equal(shortcut({ ctrlKey: true, shiftKey: true, key: 'T' }), 'new')
  assert.equal(shortcut({ ctrlKey: true, shiftKey: true, key: 'F' }), 'find')
  assert.equal(shortcut({ ctrlKey: true, key: 'w' }), 'close-tab')
  assert.equal(shortcut({ ctrlKey: true, shiftKey: true, key: 'W' }), 'close')
  assert.equal(shortcut({ ctrlKey: true, altKey: true, key: 'w' }), null)
  assert.equal(shortcut({ altKey: true, ctrlKey: true, key: 'k' }), null)
  assert.equal(queryMatch('Analíticas de modelos', 'analiticas'), true)
})

test('tabs move in both directions and swap past the middle of a neighbor', () => {
  const tabs = ['a', 'b', 'c', 'd']
  assert.equal(moveItem(tabs, 0, 2).join(''), 'bcad')
  assert.equal(moveItem(tabs, 3, 0).join(''), 'dabc')
  assert.equal(moveItem(tabs, 1, 1).join(''), 'abcd')
  assert.equal(tabs.join(''), 'abcd')
  const boxes = [
    { left: 0, width: 100 },
    { left: 100, width: 200 },
    { left: 300, width: 60 },
  ]
  for (const [from, offset, to] of [
    [0, 0, 0],
    [0, 99, 0],
    [0, 101, 1],
    [0, 260, 2],
    [2, -99, 2],
    [2, -101, 1],
    [2, -300, 0],
    [1, 31, 2],
    [1, -51, 0],
  ])
    assert.equal(dropIndex(boxes, from, offset), to)
  const ctrlShift = { ctrlKey: true, shiftKey: true }
  assert.equal(shortcut({ ...ctrlShift, key: 'PageUp' }), 'move-left')
  assert.equal(shortcut({ ...ctrlShift, key: 'PageDown' }), 'move-right')
  assert.equal(shortcut({ shiftKey: true, key: 'PageUp' }), null)
})

test('a question outranks an unread result and work in progress in split tabs', () => {
  const pane = (activity, unread = '') => ({ activity, unread })
  assert.equal(tabMark([pane('idle')]), '')
  assert.equal(tabMark([pane('working')]), 'working')
  assert.equal(tabMark([pane('working', 'done')]), 'done')
  assert.equal(tabMark([pane('idle', 'done'), pane('idle', 'error')]), 'error')
  assert.equal(tabMark([pane('idle', 'error'), pane('waiting')]), 'waiting')
  assert.equal(tabMark([pane('waiting', 'done')]), 'waiting')
})

test('only Codex can ask for an answer through its title, which is not a session name', () => {
  assert.equal(asksInTitle('codex', '[ ! ] Action Required | web'), true)
  assert.equal(asksInTitle('codex', '[ . ] Action Required'), true)
  assert.equal(asksInTitle('codex', 'Fix Action Required banner'), false)
  assert.equal(asksInTitle('claude', '[ ! ] Action Required'), false)
  assert.equal(asksInTitle(undefined, '[ ! ] Action Required'), false)
  const title = (osc) => paneTitle('', osc, 'C:\\dev\\web', 'C:\\Users\\t', 'PowerShell', 1, 'Codex')
  assert.equal(title('[ ! ] Action Required | Portada'), 'Portada')
  assert.equal(title('[ ! ] Action Required'), 'Codex · web')
})

test('tabs start on top with notices, and a corrupt position is ignored', () => {
  assert.deepEqual([readSettings(null).tabs, readSettings(null).notify], ['top', true])
  assert.equal(readSettings('{"tabs":"side","notify":false}').tabs, 'side')
  assert.equal(readSettings('{"tabs":"side","notify":false}').notify, false)
  assert.equal(readSettings('{"tabs":"left"}').tabs, 'top')
  assert.equal(shortcut({ ctrlKey: true, shiftKey: true, key: 'B' }), 'sidebar')
  assert.equal(shortcut({ ctrlKey: true, key: 'b' }), null)
})

test('terminal output survives both IPC transports and only a numeric code ends it', () => {
  const bytes = [27, 91, 0, 255]
  assert.deepEqual(terminalMessage(Uint8Array.from(bytes).buffer), Uint8Array.from(bytes))
  assert.deepEqual(terminalMessage(bytes), Uint8Array.from(bytes))
  assert.deepEqual(terminalMessage({ exit: 0 }), { exit: 0 })
  for (const bad of [null, undefined, 'text', {}, { exit: '1' }])
    assert.equal(terminalMessage(bad), null)
})

test('image paste sends each agent its own key and nothing to a plain shell', () => {
  for (const provider of ['claude', 'antigravity', 'kimi'])
    assert.equal(imagePasteKey({ provider }), '\x1bv')
  for (const provider of ['codex', 'opencode']) assert.equal(imagePasteKey({ provider }), '\x16')
  assert.equal(imagePasteKey({ program: 'otherCLI' }), '\x16')
  assert.equal(imagePasteKey({ program: 'node' }), '\x1bv')
  assert.equal(imagePasteKey({ provider: 'deepseek' }), null)
  assert.equal(imagePasteKey(undefined), null)
})

test('plain Ctrl copies only actual selections, paste works and AltGr is left alone', () => {
  const ctrl = (key, extra) => ({ key, ctrlKey: true, ...extra })
  assert.equal(shortcut(ctrl('c'), true), 'copy')
  assert.equal(shortcut(ctrl('C'), false), null)
  assert.equal(shortcut(ctrl('V')), 'paste')
  assert.equal(shortcut(ctrl('v', { shiftKey: true })), 'paste')
  assert.equal(shortcut(ctrl('c', { shiftKey: true })), 'copy')
  for (const key of ['v', 'c']) {
    assert.equal(shortcut(ctrl(key, { altKey: true }), true), null)
    assert.equal(shortcut({ key, altKey: true }, true), null)
  }
  assert.equal(readSettings(null).copyOnSelect, true)
  assert.equal(readSettings(null).closeQuotes, true)
  assert.equal(readSettings('{"closeQuotes":false}').closeQuotes, false)
  assert.equal(readSettings('{"copyOnSelect":false}').copyOnSelect, false)
})
test('agent names, terminal titles, folders and numbered shells remain distinguishable', () => {
  const title = (name, osc, cwd = 'C:\\dev\\nexo') =>
    paneTitle(name, osc, cwd, 'C:\\Users\\tester', 'PowerShell', 3)
  assert.equal(title('  Mi  proyecto  ', 'Codex'), 'Mi proyecto')
  assert.equal(title('', 'Corregir \u202eun error\x07'), 'Corregir un error')
  assert.equal(
    title('', 'C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe'),
    'nexo · PowerShell',
  )
  assert.equal(title('', 'Windows PowerShell', 'C:\\Users\\tester'), 'PowerShell 3')
  assert.equal(tabCaption('Una tarea breve'), 'Una tarea breve')
  assert.equal(tabCaption('🧑‍💻'.repeat(30)), '🧑‍💻'.repeat(26) + '…')
})

test('any foreground client has a tab label, while session names and meaningful OSC titles win', () => {
  const caption = (client, osc = '', name = '', cwd = 'C:\\Users\\tester') =>
    paneTitle(name, osc, cwd, 'C:\\Users\\tester', 'PowerShell', 5, client)
  assert.equal(caption('Antigravity', 'Windows PowerShell'), 'Antigravity 5')
  assert.equal(caption('Antigravity', 'agy', 'Revisar el catálogo'), 'Revisar el catálogo')
  assert.equal(caption('OpenCode', 'Inspeccionar cambios'), 'Inspeccionar cambios')
  assert.equal(caption('Kimi Code', '', '', 'C:\\dev\\nexo'), 'Kimi Code · nexo')
  assert.equal(caption('Mi\u202eCLI', 'C:\\Windows\\System32\\cmd.exe'), 'MiCLI 5')
  assert.equal(caption('MiCLI', 'tester'), 'MiCLI 5')
  assert.equal(caption(''), 'PowerShell 5')
})

test('Windows Insert shortcuts preserve clipboard review and AltGr', () => {
  const key = { key: 'Insert', ctrlKey: false, shiftKey: false, altKey: false }
  assert.equal(shortcut({ ...key, ctrlKey: true }, true), 'copy')
  assert.equal(shortcut({ ...key, ctrlKey: true }, false), null)
  assert.equal(shortcut({ ...key, shiftKey: true }), 'paste')
  assert.equal(shortcut({ ...key, shiftKey: true, altKey: true }), null)
  assert.equal(shortcut({ ...key, shiftKey: true, ctrlKey: true }), null)
})

test('terminal cells keep the block-art ratio across fonts, zoom and repeated fits', () => {
  // Native glyph widths in device pixels. xterm rounds WebGL down and renders
  // fallback DOM glyphs with fractional widths.
  for (const [w, h, correction] of [
    [8, 16, 0],
    [8.205, 16, 0],
    [8, 18, 1],
    [9, 20, 1],
    [10, 21, 0],
    [8.4, 18, 1],
    [16, 34, 1],
    [14, 28, 0],
    [0, 0, 0],
  ]) {
    assert.equal(terminalSpacing(w, h, 0), correction)
    assert.equal(terminalSpacing(w + correction, h, correction), correction)
  }
  assert.equal(terminalSpacing(9, 16, 1), 0)
})

test('resumes only a known client with a plain conversation id', () => {
  const id = '11111111-2222-4333-8444-555555555555'
  assert.equal(resumeCommand({ provider: 'claude', id }), 'claude --resume ' + id)
  assert.equal(resumeCommand({ provider: 'codex', id }), 'codex resume ' + id)
  assert.equal(resumeCommand({ provider: 'antigravity', id }), 'agy --conversation ' + id)
  for (const bad of ['', id + '\r', id + '; dir', '--help']) {
    assert.equal(resumeCommand({ provider: 'claude', id: bad }), null)
  }
  assert.equal(resumeCommand({ provider: 'kimi', id }), null)
  assert.equal(resumeCommand(undefined), null)
  assert.equal(readSettings(null).restore, true)
  assert.equal(readSettings('{"restore":false}').restore, false)
})

test('an order starts a known agent and never puts its text in the command line', () => {
  const file = "C:\\Users\\O'Neil\\encargos\\a.txt"
  const claude = orderCommand({ agent: 'claude', file })
  assert.match(claude, /-LiteralPath 'C:\\Users\\O''Neil\\encargos\\a\.txt'; Remove-Item/)
  assert.match(claude, /; claude --permission-mode manual .* -- \$encargo$/)
  assert.match(
    orderCommand({ agent: 'claude', file }, 'auto'),
    /; claude --permission-mode auto .* -- \$encargo$/,
  )
  assert.match(orderCommand({ agent: 'claude', file, mode: 'auto', orderMode: 'auto' }), /-mode manual /)
  assert.equal(readSettings(null).orderMode, 'manual')
  assert.equal(readSettings('{"orderMode":"auto"}').orderMode, 'auto')
  assert.equal(readSettings('{"orderMode":"bypassPermissions"}').orderMode, 'manual')
  assert.match(
    orderCommand({ agent: 'codex', file }),
    /; codex --sandbox workspace-write .* -- \$encargo$/,
  )
  assert.match(
    orderCommand({ agent: 'antigravity', file }),
    /; agy --sandbox --prompt-interactive \$encargo$/,
  )
  assert.equal(orderCommand({ agent: 'kimi', file }), null)
  assert.equal(orderCommand({ agent: 'claude', file: 'a\rdir' }), null)
})

test('faults keep the cause and leave out text typed or read by the user', () => {
  assert.match(describeFault(new TypeError('Failed to fetch')), /^TypeError: Failed to fetch/)
  let parse
  try {
    JSON.parse('clave secreta')
  } catch (e) {
    parse = e
  }
  assert.match(describeFault(parse), /^SyntaxError(?: @ [\w.-]+:\d+:\d+)?$/)
  assert.equal(describeFault('No existe C:\\cliente'), 'string')
  assert.equal(describeFault('data not found'), 'data not found')
  assert.equal(describeFault(undefined), 'undefined')
  assert.equal(describeFault(null), 'null')
})

test('a block whose reading fails is read again and nothing overtakes it', async () => {
  const got = []
  const reads = []
  let failures = 1
  const inbox = new Inbox(
    async (at) => {
      reads.push(at)
      if (at === 1 && failures-- > 0) throw new Error('perdida')
      // After a fallback Tauri delivers bytes as numbers.
      return at === 1 ? [2, 2] : Uint8Array.from([4, 4, 4]).buffer
    },
    (piece) => got.push(piece instanceof Uint8Array ? [...piece] : piece),
    () => true,
  )
  inbox.push(Uint8Array.from([1]).buffer)
  assert.deepEqual(got, [[1]])
  inbox.push({ at: 1, size: 2 })
  inbox.push([3])
  inbox.push({ at: 4, size: 3 })
  inbox.push({ exit: 0 })
  await new Promise((r) => setTimeout(r, 400))
  assert.deepEqual(reads, [1, 4, 1])
  assert.deepEqual(got, [[1], [2, 2], [3], [4, 4, 4], { exit: 0 }])
})

test('a closed session stops asking for its blocks', async () => {
  let reads = 0
  const got = []
  const inbox = new Inbox(
    async () => reads++,
    (piece) => got.push(piece),
    () => false,
  )
  inbox.push({ at: 0, size: 9 })
  await new Promise((r) => setTimeout(r, 20))
  assert.equal(reads, 0)
  assert.deepEqual(got, [{ lost: 9 }])
})

test('changes folder with a literal path', () => {
  assert.equal(folderCommand('C:\\a [2] $x & y'), "Set-Location -LiteralPath 'C:\\a [2] $x & y'")
  assert.equal(folderCommand("C:\\d'or ’ñ"), "Set-Location -LiteralPath 'C:\\d''or ’’ñ'")
  assert.equal(folderCommand('\\\\equipo\\datos'), "Set-Location -LiteralPath '\\\\equipo\\datos'")
  for (const path of ['', '~', 'HKCU:\\Software', '..\\x', '\\\\?\\C:\\x', 'C:\\a\rb'])
    assert.equal(folderCommand(path), null)
})

test('recognises only an empty prompt', () => {
  const home = 'C:\\Users\\ana'
  const free = (rows, cwd = home, cursorY = rows.length - 1, cols = 20) =>
    emptyPrompt(
      {
        baseY: 0,
        cursorY,
        length: rows.length,
        getLine: (i) =>
          rows[i] === undefined
            ? undefined
            : { isWrapped: false, translateToString: () => rows[i].trimEnd() },
      },
      cwd,
      home,
      cols,
    )
  assert.ok(free(['~ > ']))
  assert.ok(free(['hola', '', '~\\web > '], home + '\\web'))
  assert.ok(free(['D:\\una carpeta muy ', 'larga > '], 'D:\\una carpeta muy larga'))
  assert.ok(free(['~ > ', ' ', ' '], home, 0))
  assert.ok(free(["D:\\d'or 'x' (a) [2]+ > "], "D:\\d'or ’x’ (a) [2]+"))
  assert.ok(!free(['D:\\otra > '], 'D:\\obra'))
  assert.ok(!free(['~ > dir']))
  assert.ok(!free(['~ > dir > ']))
  assert.ok(!free(['~ > dir', '>> ']))
  assert.ok(!free(['~ > ', 'bck-i-search: _'], home, 0))
  assert.ok(!free(['PS C:\\Users\\ana> ']))
  assert.ok(!free(['']))
})

test('una sesión nueva hereda la carpeta de la seleccionada', () => {
  const startup = 'C:\\inicio'
  assert.equal(inheritedFolder(undefined, startup), startup)
  assert.equal(inheritedFolder({ cwd: "D:\\d'or [2]" }, startup), "D:\\d'or [2]")
  assert.equal(inheritedFolder({ cwd: 'C:\\a', session: { cwd: 'C:\\b' } }, startup), 'C:\\b')
  assert.equal(inheritedFolder({ cwd: 'C:\\a', session: {} }, startup), 'C:\\a')
  for (const cwd of ['HKLM:\\SOFTWARE', '\\\\servidor\\x', '~', ''])
    assert.equal(inheritedFolder({ cwd }, startup), startup)
})

test('Puente se ofrece una vez y nunca encima de otra instalación', () => {
  const agent = (provider, link) => ({ provider, link, problem: null })
  const fresh = [agent('claude', 'off'), agent('opencode', 'blocked'), agent('codex', 'off')]
  assert.deepEqual(bridgeOffer(fresh, false), ['claude', 'codex'])
  assert.deepEqual(bridgeOffer(fresh, true), [])
  assert.deepEqual(bridgeOffer([], false), [])
  for (const link of ['on', 'external'])
    assert.deepEqual(bridgeOffer([...fresh, agent('kimi', link)], false), [])
  assert.equal(readSettings(null).bridgeAsked, false)
  assert.equal(readSettings('{"bridgeAsked":true}').bridgeAsked, true)
})

test('el menú de agentes da la vuelta y salta a una letra', () => {
  const labels = ['Claude Code', 'Codex', 'Kimi Code', 'Pegar']
  assert.equal(menuStep('ArrowDown', 3, labels), 0)
  assert.equal(menuStep('ArrowUp', 0, labels), 3)
  assert.equal(menuStep('ArrowUp', -1, labels), 3)
  assert.equal(menuStep('c', 0, labels), 1)
  assert.equal(menuStep('C', 1, labels), 0)
  assert.equal(menuStep('k', -1, labels), 2)
  assert.equal(menuStep('x', 0, labels), null)
  assert.equal(menuStep('Escape', 0, labels), null)
  assert.equal(menuStep('ArrowDown', -1, []), null)
})
