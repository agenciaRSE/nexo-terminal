import { locale, t } from './i18n.ts'
import type {
  Activity,
  BridgeAgent,
  CommandBlock,
  Conversation,
  Exchange,
  Group,
  Mark,
  Order,
  Settings,
  Stats,
} from './types.ts'
import { providers, type Provider } from './types.ts'
const encoder = new TextEncoder()
const decoder = new TextDecoder('utf-8', { fatal: true })
const danger = /[\u0000-\u001f\u007f-\u009f\u2028\u2029\u202a-\u202e\u2066-\u2069]/
const numberFormat = new Intl.NumberFormat(locale)
const decimal = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 })

export function parsePrompt(data: string): CommandBlock | null {
  if (!data.startsWith('NEXO;') || data.length > 32768) return null
  const parts = data.split(';')
  if (parts.length !== 5 || !/^[01]$/.test(parts[2]) || !/^\d{1,12}$/.test(parts[3])) return null
  const decode = (base: string) => decoder.decode(Uint8Array.from(atob(base), (c) => c.charCodeAt(0)))
  try {
    const cwd = decode(parts[1])
    if (!cwd || danger.test(cwd)) return null
    return { cwd, error: parts[2] === '1', duration: Number(parts[3]), command: decode(parts[4]) }
  } catch {
    return null
  }
}

export function safeCommand(raw: string): string | null {
  return !raw.trim() || raw.length > 8192 || danger.test(raw) ? null : raw.trim()
}
// PowerShell also closes a literal string with typographic single quotes.
export function folderCommand(path: string): string | null {
  if (!/^(?:[a-z]:\\|\\\\[^\\?.])/i.test(path)) return null
  return safeCommand("Set-Location -LiteralPath '" + path.replace(/['\u2018-\u201b]/g, '$&$&') + "'")
}
type Screen = {
  cursorY: number
  baseY: number
  length: number
  getLine: (i: number) => TermLine | undefined
}
// True when the last thing on screen is the prompt of src/prompt.ps1 with
// nothing typed after it. Spaces are ignored because a long path can wrap.
// A new session starts where the selected one is. An agent reports its own
// folder, which the last prompt does not know after «cd x; claude». Prompts can
// come from any program or provider: only drive paths are followed.
export function inheritedFolder(
  pane: { cwd: string; session?: { cwd?: string } } | undefined,
  startup: string,
) {
  const path = pane?.session?.cwd || pane?.cwd || ''
  return /^[a-z]:\\/i.test(path) ? path : startup
}
export function emptyPrompt(screen: Screen, cwd: string, home: string, cols: number) {
  const row = screen.baseY + screen.cursorY
  const text = (i: number) => screen.getLine(i)?.translateToString(true).replace(/\s/g, '') ?? ''
  for (let i = row + 1; i < screen.length; i++) if (text(i)) return false
  const inside = cwd.toLowerCase().startsWith(home.toLowerCase() + '\\')
  const short = cwd === home ? '~' : inside ? '~' + cwd.slice(home.length) : cwd
  // Windows PowerShell replaces the characters missing from the console code page.
  const prompt = (short + '>')
    .replace(/\s/g, '')
    .replace(/[$()*+.?[\\\]^{|}]/g, '\\$&')
    .replace(/[^\u0000-\u007f]/g, '.{1,2}')
  const whole = new RegExp('^' + prompt + '$')
  // Wide characters take two columns.
  const rows = Math.ceil((short.length * 2 + 3) / cols) + 1
  let shown = ''
  for (let i = row; i >= 0 && i > row - rows; i--) {
    shown = text(i) + shown
    if (whole.test(shown)) return true
  }
  return false
}
const MAX_FOLDERS = 30
/** Windows ignores case and a final separator, except in the root of a drive. */
export function folderKey(path: string) {
  return path.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase()
}
export function splitFolder(path: string) {
  const clean = path.replace(/\\+$/, '')
  const cut = clean.lastIndexOf('\\')
  // The root of a drive or of a network share has no parent worth showing.
  if (cut < 2 || /^\\\\[^\\]+\\[^\\]+$/.test(clean)) return { parent: '', leaf: path }
  return { parent: cut === 2 ? clean.slice(0, 3) : clean.slice(0, cut), leaf: clean.slice(cut + 1) }
}
/** Where to offer a new project: the last place used and those of recent folders. */
export function projectPlaces(last: string, current: string, recent: string[], home: string) {
  // Next to the home folder there are only other users.
  const parent = (f: string) => (folderKey(f) === folderKey(home) ? home : splitFolder(f).parent)
  const list = [last, parent(current), current, ...recent.map(parent), home]
  return list
    .filter((f, i) => folderCommand(f) && list.findIndex((g) => folderKey(g) === folderKey(f)) === i)
    .slice(0, 6)
}
// A folder that comes back with its tab is not a new visit. It only fills the end.
export function addFolder(list: string[], path: string, restored = false): string[] {
  if (!folderCommand(path)) return list
  const key = folderKey(path)
  if (restored && list.some((f) => folderKey(f) === key)) return list
  const rest = list.filter((f) => folderKey(f) !== key)
  return (restored ? [...rest, path] : [path, ...rest]).slice(0, MAX_FOLDERS)
}
export function readFolders(raw: string | null): string[] {
  try {
    const saved: unknown = JSON.parse(raw ?? '[]')
    if (!Array.isArray(saved)) return []
    return saved.reduce<string[]>((l, f) => (typeof f === 'string' ? addFolder(l, f, true) : l), [])
  } catch {
    return []
  }
}
export function hasBreaks(raw: string) {
  return danger.test(raw)
}
export function limitUtf8(s: string, max: number): string {
  const b = encoder.encode(s)
  if (b.length <= max) return s
  let end = max
  while (end > 0 && (b[end] & 192) === 128) end--
  return decoder.decode(b.subarray(0, end))
}
type TermLine = { isWrapped: boolean; translateToString: (trim: boolean) => string }
export function readRows(
  get: (i: number) => TermLine | undefined,
  start: number,
  end: number,
  max = 32768,
) {
  const first = Math.max(start, end - 299)
  const rows: string[] = []
  for (let i = first; i <= end; i++) {
    const row = get(i)
    if (!row) continue
    if (row.isWrapped && rows.length) rows[rows.length - 1] += row.translateToString(true)
    else rows.push(row.translateToString(true))
  }
  const text = rows.join('\n').trim()
  const b = encoder.encode(text)
  if (b.length <= max) return { text, partial: first > start }
  // Keep the last lines (including any diagnostic), starting at a UTF-8 boundary.
  let offset = b.length - max
  while (offset < b.length && (b[offset] & 192) === 128) offset++
  return { text: decoder.decode(b.subarray(offset)), partial: true }
}
export function historyFor(turns: Exchange[]): Exchange[] {
  let budget = 32768
  const result: Exchange[] = []
  for (const turn of turns.slice(-6).reverse()) {
    budget -= encoder.encode(turn.question).length + encoder.encode(turn.answer).length
    if (budget < 0) break
    result.unshift(turn)
  }
  return result
}
export function parseAnswer(source: string) {
  const blocks: { kind: 'code' | 'text'; text: string; lang?: string }[] = []
  const fence = /^```([a-zA-Z0-9_#+.-]{0,40})[ \t]*\r?\n([\s\S]*?)^```[ \t]*\r?$/gm
  let index = 0
  function prose(s: string) {
    if (s.trim()) blocks.push({ kind: 'text', text: s.trim() })
  }
  for (const m of source.matchAll(fence)) {
    prose(source.slice(index, m.index))
    blocks.push({ kind: 'code', lang: m[1], text: m[2].replace(/\r?\n$/, '') })
    index = m.index + m[0].length
  }
  prose(source.slice(index))
  return blocks
}
export function formatTime(ms: number): string {
  if (ms < 1000) return `${ms} ms`
  if (ms < 60000) return `${decimal.format(ms / 1000)} s`
  return `${Math.floor(ms / 60000)} min ${Math.floor((ms % 60000) / 1000)} s`
}
export function formatTokens(n: number | null) {
  return n === null ? '—' : numberFormat.format(n)
}
export function formatModel(id: string) {
  if (id === 'default') return t('Predeterminado')
  if (id.startsWith('gguf/')) return id.slice(5)
  const server = /^(\d{1,5})\/(.+)$/.exec(id)
  if (server) return t('{0} · puerto {1}', server[2], server[1])
  const m = /^(?:claude-)?(haiku|sonnet|opus)(?:-(\d+)(?:-(\d{1,2}))?(?:-(\d{8}))?)?$/.exec(id)
  if (!m) return id.replace(/^gpt-/, 'GPT-')
  const family = m[1][0].toUpperCase() + m[1].slice(1)
  return (
    'Claude ' + family + (m[2] ? ' ' + m[2] : '') + (m[3] ? '.' + m[3] : '') + (m[4] ? ' · ' + m[4] : '')
  )
}
export type RankBy = 'calls' | 'tokens' | 'meanMs' | 'errors' | 'usd' | 'helpful'
export function inactiveProviders(groups: Pick<Group, 'name'>[]) {
  const active = new Set(groups.map((g) => g.name))
  return (Object.keys(providers) as Provider[]).filter((id) => !active.has(id))
}
export function rankValue(s: Stats, by: RankBy): number | null {
  switch (by) {
    case 'tokens':
      return s.measured ? s.tokens : null
    case 'meanMs':
      return s.timed ? s.meanMs : null
    case 'usd':
      return s.billed ? s.usd : null
    case 'helpful':
      return s.rated ? s.helpful / s.rated : null
    default:
      return s[by]
  }
}
export function orderGroups(groups: Group[], by: RankBy) {
  return groups.toSorted((a, b) => {
    const x = rankValue(a.stats, by),
      y = rankValue(b.stats, by)
    if (x === y)
      return (by === 'helpful' && b.stats.rated - a.stats.rated) || b.stats.calls - a.stats.calls
    if (x === null) return 1
    if (y === null) return -1
    return by === 'meanMs' ? x - y : y - x
  })
}
export function readSettings(raw: string | null): Settings {
  let val: Record<string, unknown> = {}
  try {
    const parsed = JSON.parse(raw ?? '{}')
    if (parsed && typeof parsed === 'object') val = parsed
  } catch {
    /* reset invalid preferences */
  }
  const int = (k: string, lo: number, hi: number, fallback: number) => {
    const x = val[k]
    return typeof x === 'number' && Number.isInteger(x) && x >= lo && x <= hi ? x : fallback
  }
  return {
    language: val.language === 'es' || val.language === 'en' ? val.language : 'auto',
    shell: typeof val.shell === 'string' ? val.shell : '',
    startupFolder: typeof val.startupFolder === 'string' ? val.startupFolder : '',
    screenReader: val.screenReader === true,
    panel: val.panel !== false,
    welcome: val.welcome !== false,
    confirmClose: val.confirmClose !== false,
    restore: val.restore !== false,
    updates: val.updates !== false,
    copyOnSelect: val.copyOnSelect !== false,
    closeQuotes: val.closeQuotes !== false,
    tabs: val.tabs === 'side' ? 'side' : 'top',
    notify: val.notify !== false,
    orderMode: val.orderMode === 'auto' ? 'auto' : 'manual',
    bridgeAsked: val.bridgeAsked === true,
    renderer: val.renderer === 'dom' ? 'dom' : 'auto',
    fontSize: int('fontSize', 11, 24, 14),
    scrollback: int('scrollback', 1000, 50000, 10000),
    cursor: val.cursor === 'bar' || val.cursor === 'underline' ? val.cursor : 'block',
    strategy: val.strategy === 'fast' || val.strategy === 'quality' ? val.strategy : 'balanced',
    provider:
      typeof val.provider === 'string' && Object.hasOwn(providers, val.provider)
        ? (val.provider as Provider)
        : null,
  }
}
/** Offer Puente once, and only for agents that nobody has connected yet. */
export function bridgeOffer(agents: BridgeAgent[], asked: boolean): Provider[] {
  if (asked || agents.some((a) => a.link === 'on' || a.link === 'external')) return []
  return agents.filter((a) => a.link === 'off').map((a) => a.provider)
}
// Codex reports a pending question only in its title, blinking between both signs.
const asking = /^\[ [!.] \] Action Required(?:\s*[|·:-]\s*)?/
export function asksInTitle(provider: string | undefined, title: string) {
  return provider === 'codex' && asking.test(title)
}
const rank: Mark[] = ['', 'working', 'done', 'error', 'waiting']
// A question outranks an unread result, and both outrank work in progress.
export function tabMark(panes: { activity: Activity; unread: '' | 'done' | 'error' }[]): Mark {
  return panes
    .map(
      (p): Mark =>
        p.activity === 'waiting' ? 'waiting' : p.unread || (p.activity === 'working' ? 'working' : ''),
    )
    .reduce((a, b) => (rank.indexOf(b) > rank.indexOf(a) ? b : a), '')
}
export const markText: Record<Mark, string> = {
  '': '',
  working: t('Trabajando…'),
  done: t('Ha terminado'),
  error: t('Ha fallado'),
  waiting: t('Espera respuesta'),
}

// OSC titles are untrusted terminal output. Display them as plain text only.
export function paneTitle(
  agent: string,
  osc: string,
  cwd: string,
  home: string,
  shell: string,
  index: number,
  program = '',
) {
  function clean(raw: string) {
    return raw
      .slice(0, 2048)
      .replace(/[\p{Cc}\p{Bidi_Control}]/gu, '')
      .replace(/\s+/g, ' ')
      .trim()
  }
  const name = clean(agent)
  if (name) return name
  const title = clean(osc).replace(asking, '')
  const simple = title.replace(/^(?:administrator|administrador):\s*/i, '')
  const folder = clean(
    cwd
      .replace(/[\\/]+$/, '')
      .split(/[\\/]/)
      .pop() ?? '',
  )
  const client = clean(program)
  const generic =
    /^(?:.*[\\/])?(?:windows powershell|powershell(?: 7)?|pwsh|cmd|bash|wsl|git bash)(?:\.exe)?$/i
  const same = (v: string) => v.toLowerCase() === simple.toLowerCase()
  if (
    simple &&
    !generic.test(simple) &&
    !(
      client &&
      (same(folder) || same(cwd) || same(client) || /^(?:MINGW\w*|CLANG\w*|MSYS):\//i.test(simple))
    )
  )
    return title
  if (folder && cwd.toLowerCase() !== home.toLowerCase())
    return client ? client + ' · ' + folder : folder + ' · ' + shell
  return (client || shell) + ' ' + index
}

const clusters = new Intl.Segmenter('es', { granularity: 'grapheme' })
export function tabCaption(title: string) {
  let n = 0
  for (const part of clusters.segment(title)) {
    if (++n > 26) return title.slice(0, part.index) + '…'
  }
  return title
}

// One failed IPC request makes Tauri use postMessage for the rest of the page.
// It then delivers binary chunks as arrays of numbers. Only an explicit exit
// code may end a session, never a message in an unexpected format.
export function terminalMessage(message: unknown): Uint8Array | { exit: number } | null {
  if (message instanceof ArrayBuffer) return new Uint8Array(message)
  if (Array.isArray(message)) return Uint8Array.from(message)
  const exit = (message as { exit?: unknown } | null)?.exit
  return typeof exit === 'number' ? { exit } : null
}

// Nexo owns Ctrl+V to review text. The agents read images from the Windows
// clipboard themselves, so they only need the key they expect for that.
export function imagePasteKey(client?: { provider?: string; program?: string }) {
  // Kimi is only seen as Node until it saves a session. Node agents use Alt+V on Windows.
  if (client?.program) return client.program.toLowerCase() === 'node' ? '\x1bv' : '\x16'
  switch (client?.provider) {
    case 'claude':
    case 'antigravity':
    case 'kimi':
      return '\x1bv'
    case 'codex':
    case 'opencode':
      return '\x16'
    default:
      return null
  }
}

// Only these clients accept the id that Nexo reads from their own session file.
export function resumeCommand(session?: Conversation): string | null {
  if (!session || !/^[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}$/i.test(session.id)) return null
  switch (session.provider) {
    case 'claude':
      return 'claude --resume ' + session.id
    case 'codex':
      return 'codex resume ' + session.id
    case 'antigravity':
      return 'agy --conversation ' + session.id
    default:
      return null
  }
}

// The text is read into a variable, so nothing in it is parsed as a command.
// Only the user chooses the permissions, in Settings. An order cannot ask for them.
export function orderCommand(
  { agent, file }: Pick<Order, 'agent' | 'file'>,
  mode: Settings['orderMode'] = 'manual',
): string | null {
  const agents: Record<string, string> = {
    claude: t("claude --permission-mode {0} --name 'Encargo' -- $encargo", mode),
    codex: 'codex --sandbox workspace-write --ask-for-approval on-request -- $encargo',
    antigravity: 'agy --sandbox --prompt-interactive $encargo',
  }
  const start = agents[agent]
  if (!start || /[\r\n\0]/.test(file)) return null
  const path = "'" + file.replace(/['‘’‚‛]/g, '$&$&') + "'"
  return `$encargo = Get-Content -Raw -Encoding UTF8 -LiteralPath ${path}; Remove-Item -LiteralPath ${path}; ${start}`
}

// Keys of a menu. A letter goes to the next entry that starts with it.
export function menuStep(key: string, at: number, labels: string[]): number | null {
  const n = labels.length
  if (!n) return null
  if (key === 'ArrowDown') return (at + 1) % n
  if (key === 'ArrowUp') return (Math.max(at, 0) - 1 + n) % n
  if (key === 'Home') return 0
  if (key === 'End') return n - 1
  if (key.length !== 1) return null
  for (let i = 1; i <= n; i++) {
    const next = (at + i + n) % n
    if (labels[next].toLowerCase().startsWith(key.toLowerCase())) return next
  }
  return null
}

export function moveItem<T>(items: readonly T[], from: number, to: number) {
  const next = [...items]
  next.splice(to, 0, ...next.splice(from, 1))
  return next
}
// A tab changes places when its leading edge passes the middle of a neighbor.
export function dropIndex(
  boxes: readonly { left: number; width: number }[],
  from: number,
  offset: number,
) {
  const left = boxes[from].left + offset
  const right = left + boxes[from].width
  const middle = (i: number) => boxes[i].left + boxes[i].width / 2
  let to = from
  while (to < boxes.length - 1 && right > middle(to + 1)) to++
  if (to === from) while (to > 0 && left < middle(to - 1)) to--
  return to
}

// xterm rounds WebGL glyphs down to device pixels. Compensate only
// when the gap exceeds half a pixel, and don't accumulate it on refit.
export function terminalSpacing(width: number, height: number, current: number) {
  if (width <= 0 || height <= 0) return 0
  const gap = Math.round(height) / 2 - (width - current)
  return Math.max(0, Math.ceil(gap - 0.5))
}

export function shortcut(
  e: Pick<KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'key'>,
  selected = false,
): string | null {
  if (e.altKey) return null
  if (e.key === 'Insert' && e.ctrlKey !== e.shiftKey)
    return e.shiftKey ? 'paste' : e.ctrlKey && selected ? 'copy' : null
  if (!e.ctrlKey) return null
  const k = e.key.toLowerCase()
  if (k === 'c' && (selected || e.shiftKey)) return 'copy'
  if (k === 'v') return 'paste'
  const keys: Record<string, string> = e.shiftKey
    ? {
        t: 'new',
        d: 'split',
        w: 'close',
        f: 'find',
        p: 'palette',
        a: 'assistant',
        h: 'history',
        b: 'sidebar',
        o: 'folders',
        l: 'clear',
        pageup: 'move-left',
        pagedown: 'move-right',
        '+': 'bigger',
      }
    : {
        k: 'palette',
        w: 'close-tab',
        ',': 'settings',
        tab: 'next',
        '=': 'bigger',
        '+': 'bigger',
        '-': 'smaller',
        '0': 'normal',
      }
  if (e.shiftKey && k === 'tab') return 'previous'
  return Object.hasOwn(keys, k) ? keys[k] : null
}
export function queryMatch(text: string, q: string) {
  const fold = (s: string) =>
    s
      .toLowerCase()
      .normalize('NFD')
      .replace(/\p{Diacritic}/gu, '')
  return fold(text).includes(fold(q.trim()))
}
