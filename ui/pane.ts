import { t, tr } from './i18n.ts'
import { Channel, invoke } from '@tauri-apps/api/core'
import { Terminal, type IMarker } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { SearchAddon } from '@xterm/addon-search'
import { RotateCcw, X, SquareTerminal, CircleAlert } from 'lucide'
import { el, button, ib, confirmDialog, note, icon } from './dom.ts'
import { fault } from './faults.ts'
import { Inbox } from './inbox.ts'
import {
  asksInTitle,
  imagePasteKey,
  terminalSpacing,
  paneTitle,
  formatTime,
  hasBreaks,
  readRows,
  parsePrompt,
  resumeCommand,
  safeCommand,
  folderCommand,
  emptyPrompt,
} from './logic.ts'
import type { State } from './state.ts'
import {
  providers,
  type Activity,
  type CommandBlock,
  type Conversation,
  type Shell,
  type Status,
  type TerminalClient,
} from './types.ts'
import { welcome } from './welcome.ts'
import { installTerminalLinks } from './terminal-links.ts'
import { TerminalWords, conptyInput, quoteKey } from './terminal-words.ts'

export type Block = CommandBlock & { output: string; partial: boolean; marker?: IMarker }
export type Signal = 'waiting' | 'done' | 'error' | 'bell'
type Actions = {
  activate: () => void
  update: () => void
  rename: () => void
  marked: () => void
  signal: (kind: Signal, delivered: boolean) => void
  close: () => void
  again: () => void
  run: (id: string) => void
  menu: (x: number, y: number) => void
}
let nextId = 0

const theme = {
  background: '#151616',
  foreground: '#e2e4e0',
  cursor: '#a3f1cd',
  cursorAccent: '#151616',
  selectionBackground: '#3d504a',
  black: '#262827',
  red: '#ff8a80',
  green: '#98e6b9',
  yellow: '#f4d18c',
  blue: '#98baff',
  magenta: '#ceacf7',
  cyan: '#8edddd',
  white: '#e6e8e4',
  brightBlack: '#8f9792',
  brightRed: '#ffaaa5',
  brightGreen: '#acf4ce',
  brightYellow: '#ffe4a8',
  brightBlue: '#b1ccff',
  brightMagenta: '#e4caff',
  brightCyan: '#adf6f7',
  brightWhite: '#ffffff',
}
export class Pane {
  id = ++nextId
  root = el('div', 'pane')
  host = el('div', 'term-host')
  term: Terminal
  private client?: TerminalClient
  private reported: Activity = 'idle'
  activity: Activity = 'idle'
  unread: '' | 'done' | 'error' = ''
  private get editor() {
    return this.client?.provider ?? (this.client ? 'program' : this.shell.id)
  }
  shell: Shell
  state: State
  actions: Actions
  fit = new FitAddon()
  search = new SearchAddon()
  blocks: Block[] = []
  cwd: string
  ready = false
  ended = false
  disposed = false
  renderer = 'DOM'
  private initialFolder: string
  private heading = el('div', 'pane-head')
  private caption = el('span', 'ellipsis')
  private agentTitle = ''
  private oscTitle = ''
  private selection = new AbortController()
  private words: TerminalWords
  private reviewingPaste = false
  private dragging = false
  private observer: ResizeObserver
  private intro?: HTMLElement
  private marker?: IMarker
  private pendingBytes = 0
  private painted = 0
  private turn = 0
  private ackTimer = 0
  private resizeFrame = 0
  private lastSize = ''
  private writing = Promise.resolve()
  private gl?: { dispose: () => void }
  private initialCommands: string[] = []
  // PowerShell has shown its prompt and no line has been sent since.
  private prompted = false
  // Its line editor can complete quotes.
  private quotes = false
  session?: Conversation
  // While a restored client starts, keep its conversation until it reports one.
  private resuming = false
  private resumeTimer = 0
  private fallback?: string
  private resume?: { command: string; delay: number }

  constructor(
    state: State,
    shell: Shell,
    folder: string,
    actions: Actions,
    withIntro: boolean,
    restored?: { session?: Conversation; command?: string; delay: number },
    // Used if the folder taken from another session is no longer there.
    fallback?: string,
  ) {
    this.fallback = fallback
    const command = resumeCommand(restored?.session)
    if (restored && command) {
      this.session = restored.session
      this.resuming = true
      this.resume = { command, delay: restored.delay }
    } else if (restored?.command) {
      this.resume = { command: restored.command, delay: restored.delay }
    }
    this.shell = shell
    this.state = state
    this.actions = actions
    this.cwd = folder || state.data.home
    this.initialFolder = folder
    const prefs = state.prefs
    this.term = new Terminal({
      allowProposedApi: true,
      allowTransparency: false,
      scrollback: prefs.scrollback,
      screenReaderMode: prefs.screenReader,
      // Block and Braille art expects two columns to span the height of one row.
      fontFamily: '"Cascadia Mono", "JetBrains Mono", Consolas, monospace',
      fontSize: prefs.fontSize,
      lineHeight: 1,
      theme,
      cursorStyle: prefs.cursor,
      cursorBlink: false,
      cursorInactiveStyle: 'outline',
      tabStopWidth: 8,
      windowsPty: { backend: 'conpty' },
      logLevel: 'off',
      rightClickSelectsWord: false,
    })
    this.words = new TerminalWords(this.term)
    this.heading.append(
      icon(SquareTerminal, 15),
      this.caption,
      ib(X, t('Cerrar panel'), () => actions.close()),
    )
    this.refreshTitle()
    this.root.append(this.heading)
    if (withIntro && prefs.welcome) {
      this.intro = welcome(state.data.version, shell.name, state.data.arch, actions.run)
      this.root.append(this.intro)
    }
    this.root.append(this.host)
    this.root.addEventListener('pointerdown', () => actions.activate())
    this.root.addEventListener('focusin', () => actions.activate())
    this.observer = new ResizeObserver(() => this.scheduleFit())
  }

  get title() {
    return paneTitle(
      this.agentTitle,
      this.oscTitle,
      this.cwd,
      this.state.data.home,
      this.shell.name,
      this.id,
      this.client?.provider ? providers[this.client.provider] : this.client?.program,
    )
  }
  setSession(title: string, client?: TerminalClient, session?: Conversation | null) {
    if (this.ended || this.disposed) return
    if (session || (this.client && !client)) this.resuming = false
    if (!this.resuming) this.session = session ?? undefined
    if (this.client?.provider !== client?.provider || this.client?.program !== client?.program) {
      this.words.reset()
      if (this.client && !client) this.oscTitle = ''
    }
    this.client = client
    this.agentTitle = title
    this.refreshTitle()
  }
  get agent() {
    return this.client?.provider ? providers[this.client.provider] : t('El agente')
  }
  setActivity(reported: Activity, ended: { status: Status; delivered: boolean }[]) {
    if (this.ended || this.disposed) return
    // A new turn makes the previous result old, even if nobody opened the tab.
    if (reported === 'working' && this.reported === 'idle') this.unread = ''
    this.reported = reported
    const last = ended.at(-1)
    if (last) this.actions.signal(last.status === 'error' ? 'error' : 'done', last.delivered)
    this.refreshActivity()
  }
  private refreshActivity() {
    const next = asksInTitle(this.client?.provider, this.oscTitle) ? 'waiting' : this.reported
    const asked = next === 'waiting' && this.activity !== 'waiting'
    this.activity = next
    if (asked) this.actions.signal('waiting', false)
    this.actions.marked()
  }
  private startResume() {
    const next = this.resume
    if (!next) return
    this.resume = undefined
    this.resumeTimer = window.setTimeout(() => {
      this.resumeTimer = 0
      this.write(next.command + '\r')
    }, next.delay)
  }
  // Typing first means that the user wants the interpreter.
  private cancelResume() {
    if (!this.resume && !this.resumeTimer) return
    window.clearTimeout(this.resumeTimer)
    this.resumeTimer = 0
    this.resume = undefined
    this.resuming = false
    this.session = undefined
  }
  private resetActivity() {
    this.reported = 'idle'
    this.refreshActivity()
  }
  // Codex, Claude Code and the clients with a session file report their turns.
  // For the rest, a bell or a terminal notification is the only signal.
  private bell() {
    if (this.client?.provider && ['opencode', 'warp'].includes(this.client.provider))
      this.actions.signal('bell', false)
  }
  private refreshTitle() {
    const title = this.title
    if (this.caption.textContent === title) return
    this.caption.textContent = title
    this.caption.title = title
    if (this.root.isConnected) this.actions.rename()
  }

  // Only PowerShell announces its prompt. Anything written while a program or
  // an agent is running, or after a draft, would end up in their input.
  get free() {
    const screen = this.term.buffer.active
    return (
      this.prompted &&
      this.ready &&
      !this.ended &&
      !this.disposed &&
      !this.client &&
      !this.resume &&
      !this.resumeTimer &&
      !this.reviewingPaste &&
      screen.type === 'normal' &&
      // Other providers, such as the registry, resolve paths differently.
      /^(?:[a-z]:\\|\\\\)/i.test(this.cwd) &&
      emptyPrompt(screen, this.cwd, this.state.data.home, this.term.cols)
    )
  }
  changeFolder(path: string) {
    const command = folderCommand(path)
    if (!command || !this.free) return false
    this.words.reset()
    this.write(command + '\r')
    return true
  }

  launch(command: string) {
    if (!this.free) return false
    this.words.reset()
    this.intro?.remove()
    this.write(command + '\r')
    return true
  }

  // The right button belongs to the menu of Nexo. Neither xterm nor a program
  // that tracks the mouse may act on the same click.
  private openMenu() {
    for (const kind of ['mousedown', 'mouseup'] as const)
      this.host.addEventListener(
        kind,
        (e) => {
          if (e.button === 2) e.stopImmediatePropagation()
        },
        true,
      )
    this.host.addEventListener(
      'contextmenu',
      (e) => {
        e.preventDefault()
        e.stopImmediatePropagation()
        this.actions.menu(e.clientX, e.clientY)
      },
      true,
    )
  }

  private copySelection() {
    // Programmatic selections (e.g. search matches) must never touch the clipboard.
    const options = { signal: this.selection.signal }
    this.host.addEventListener(
      'mousedown',
      (e) => {
        this.words.reset()
        this.dragging = e.isTrusted && e.button === 0 && this.state.prefs.copyOnSelect
      },
      options,
    )
    window.addEventListener(
      'blur',
      () => {
        this.dragging = false
      },
      options,
    )
    window.addEventListener(
      'mouseup',
      (e) => {
        if (!this.dragging || !e.isTrusted || e.button !== 0) return
        this.dragging = false
        if (this.disposed || !this.term.hasSelection() || !this.state.prefs.copyOnSelect) return
        const text = this.term.getSelection()
        if (text)
          void navigator.clipboard
            .writeText(text)
            .catch(() => note(t('No se pudo copiar la selección. Usa Ctrl + C.')))
      },
      options,
    )
  }

  mount() {
    const term = this.term
    term.loadAddon(this.fit)
    term.loadAddon(this.search)
    installTerminalLinks(term, this.host, (url) => {
      void invoke('open_terminal_link', { url }).catch(note)
    })
    term.open(this.host)
    term.element
      ?.querySelector('textarea')
      ?.setAttribute('aria-label', t('Entrada de ') + this.shell.name)
    term.attachCustomKeyEventHandler((event) => {
      if (event.type !== 'keydown' || !this.ready || this.ended) return true
      const data = this.words.key(event, this.editor)
      if (data === undefined) return true
      event.preventDefault()
      event.stopPropagation()
      if (data) this.write(data)
      return false
    })
    term.onSelectionChange(() => {
      // xterm clears its selection just before delivering a printable key.
      if (!term.hasSelection())
        queueMicrotask(() => {
          if (!term.hasSelection()) this.words.reset()
        })
    })
    term.onData((data) => {
      const s = conptyInput(data)
      // The confirmation belongs to this pane. A temporary focus report
      // makes Claude hide its caret before the replacement can be checked.
      if (s === '\x1b[I' || s === '\x1b[O') {
        if (!this.reviewingPaste) this.write(s)
        return
      }
      // xterm also answers queries from the shell here, always as escape sequences.
      if (s && (s[0] !== '\x1b' || s.startsWith('\x1b[200~'))) this.cancelResume()
      if (s.startsWith('\x1b[200~') || (s && s.charCodeAt(0) >= 32 && s !== '\x7f')) {
        const erase = this.words.replace(this.editor)
        if (erase) this.write(erase)
      } else this.words.reset()
      if (s.includes('\r') && !['powershell', 'pwsh'].includes(this.shell.id)) this.intro?.remove()
      if (!this.ready && !this.ended) {
        this.initialCommands.push(s)
        return
      }
      const editing = this.prompted && this.quotes && !this.client && this.state.prefs.closeQuotes
      this.write(editing ? quoteKey(s) : s)
    })
    term.onBinary((s) => this.write(s))
    term.onTitleChange((title) => {
      this.oscTitle = title
      this.refreshTitle()
      if (asksInTitle(this.client?.provider, title) !== (this.activity === 'waiting'))
        this.refreshActivity()
    })
    term.onBell(() => this.bell())
    term.parser.registerOscHandler(9, (data) => {
      // OSC 9;4 reports progress.
      if (!data.startsWith('4;')) this.bell()
      return true
    })
    this.openMenu()
    this.copySelection()
    term.parser.registerOscHandler(52, () => true)
    term.parser.registerOscHandler(633, (raw) => this.onPrompt(raw))
    // Capture paste before xterm turns newlines into Enter.
    this.host.addEventListener(
      'paste',
      (event) => {
        event.stopImmediatePropagation()
        event.preventDefault()
        const s = event.clipboardData?.getData('text/plain')
        if (s) void this.paste(s)
        else if ([...(event.clipboardData?.items ?? [])].some((i) => i.type.startsWith('image/')))
          this.pasteImage()
      },
      true,
    )
    this.observer.observe(this.host)
    window.addEventListener('resize', () => this.scheduleFit(), { signal: this.selection.signal })
    this.configureRenderer()
    void this.start().catch((e) => this.end(tr(e)))
  }
  private async configureRenderer() {
    if (this.state.prefs.renderer !== 'auto') return
    try {
      const { WebglAddon } = await import('@xterm/addon-webgl')
      if (this.disposed || this.gl || this.state.prefs.renderer !== 'auto') return
      const addon = new WebglAddon()
      addon.onContextLoss(() => {
        addon.dispose()
        this.gl = undefined
        this.renderer = 'DOM'
        this.scheduleFit()
        this.actions.update()
      })
      this.term.loadAddon(addon)
      this.gl = addon
      this.renderer = 'WebGL'
      this.scheduleFit()
      this.actions.update()
    } catch {
      this.renderer = 'DOM'
    }
  }
  private fitTerminal() {
    const screen = this.host.querySelector<HTMLElement>('.xterm-screen')
    if (screen?.clientWidth && screen.clientHeight) {
      const { cols, rows, options } = this.term
      const canvas = this.gl ? screen.querySelector('canvas') : null
      const w = (canvas?.width ?? screen.clientWidth * devicePixelRatio) / cols
      const h = (canvas?.height ?? screen.clientHeight * devicePixelRatio) / rows
      const spacing = terminalSpacing(w, h, options.letterSpacing ?? 0)
      if (spacing !== options.letterSpacing) options.letterSpacing = spacing
    }
    this.fit.fit()
  }
  private async start() {
    this.fitTerminal()
    const { cols, rows } = this.term
    this.lastSize = cols + 'x' + rows
    const inbox = new Inbox(
      (at) => invoke('terminal_read', { id: this.id, at }),
      (data) => {
        if (this.disposed) return
        if (data instanceof Uint8Array) {
          this.term.write(data, () => this.ack(data.length))
        } else if (!data) {
          fault('message', t('formato inesperado'))
        } else if ('exit' in data) {
          this.end(t('Sesión finalizada · código {0}', data.exit))
          void invoke('terminal_close', { id: this.id })
        } else {
          fault('message', t('bloque perdido · {0} bytes', data.lost))
          this.term.write(t('\r\n[Nexo: falta parte de la salida]\r\n'), () => this.ack(data.lost))
        }
      },
      () => !this.disposed,
    )
    const stream = new Channel<unknown>()
    stream.onmessage = (message) => inbox.push(message)
    try {
      if (
        this.fallback !== undefined &&
        this.initialFolder !== this.fallback &&
        !(await invoke<boolean>('folder_exists', { path: this.initialFolder }))
      ) {
        this.initialFolder = this.fallback
        this.cwd = this.fallback || this.state.data.home
        this.refreshTitle()
      }
      if (this.disposed) return
      await invoke('open_terminal', {
        id: this.id,
        shell: this.shell.id,
        cwd: this.initialFolder || null,
        cols,
        rows,
        stream,
      })
      if (this.disposed) {
        await invoke('terminal_close', { id: this.id })
        return
      }
      if (this.ended) return
      this.ready = true
      for (const s of this.initialCommands) this.write(s)
      this.initialCommands.length = 0
      // PowerShell announces its prompt. The other interpreters read ahead.
      if (!['powershell', 'pwsh'].includes(this.shell.id)) this.startResume()
      this.scheduleFit()
      this.actions.update()
    } catch (e) {
      this.end(tr(e))
    }
  }
  private ack(bytes: number) {
    if (this.disposed || this.ended) return
    this.pendingBytes += bytes
    if (this.pendingBytes >= 65536) this.flushAck()
    else if (!this.ackTimer) this.ackTimer = window.setTimeout(() => this.flushAck(), 18)
  }
  private flushAck() {
    window.clearTimeout(this.ackTimer)
    this.ackTimer = 0
    const size = this.pendingBytes
    this.pendingBytes = 0
    this.painted += size
    if (size && !this.disposed)
      void invoke('terminal_ack', { id: this.id, total: this.painted }).catch(note)
  }
  private onPrompt(raw: string) {
    if (raw === 'NEXO-QUOTES') return (this.quotes = true)
    const block = parsePrompt(raw)
    if (!block) return false
    const marker = this.term.registerMarker(0)
    if (block.command) {
      const previous = this.marker
      let output = ''
      let partial = false
      if (previous && marker) {
        const buf = this.term.buffer.active
        const lost = previous.isDisposed || previous.line < 0
        let first = lost ? 0 : previous.line + 1
        if (!lost) while (first < marker.line && buf.getLine(first)?.isWrapped) first++
        const budget = 32768 - new TextEncoder().encode(block.command).length - 64
        const sample = readRows((i) => buf.getLine(i), first, marker.line - 1, Math.max(0, budget))
        partial = lost || sample.partial
        output = partial && sample.text ? t('[Salida parcial]\n{0}', sample.text) : sample.text
      }
      this.blocks.unshift({ ...block, cwd: this.cwd, output, partial, marker: previous })
      if (this.blocks.length > 80) this.blocks.pop()?.marker?.dispose()
      if (previous && !previous.isDisposed) {
        const deco = this.term.registerDecoration({
          marker: previous,
          anchor: 'left',
          width: 1,
          layer: 'top',
        })
        deco?.onRender((node) => {
          node.classList.add('command-mark')
          node.dataset.error = String(block.error)
          node.title = (block.error ? 'Error' : t('Completado')) + ' · ' + formatTime(block.duration)
        })
      }
      this.intro?.remove()
    } else {
      this.marker?.dispose()
    }
    this.marker = marker
    this.prompted = true
    if (this.resume) this.startResume()
    else if (!this.resumeTimer) {
      this.resuming = false
      this.session = undefined
    }
    this.client = undefined
    this.agentTitle = ''
    this.words.reset()
    this.cwd = block.cwd
    this.oscTitle = ''
    this.refreshTitle()
    this.resetActivity()
    this.actions.update()
    return true
  }
  visibleText() {
    const buf = this.term.buffer.active
    const sample = readRows(
      (i) => buf.getLine(i),
      buf.viewportY,
      buf.viewportY + this.term.rows - 1,
      32736,
    )
    return sample.partial ? t('[Salida parcial]\n{0}', sample.text) : sample.text
  }
  end(message: string) {
    if (this.ended || this.disposed) return
    this.ended = true
    this.oscTitle = ''
    this.resetActivity()
    this.root.append(
      el(
        'div',
        'session-end',
        icon(CircleAlert, 16),
        el('span', '', message),
        button(t('Reabrir'), this.actions.again, 'secondary', RotateCcw),
      ),
    )
    this.actions.update()
  }
  scheduleFit() {
    cancelAnimationFrame(this.resizeFrame)
    this.resizeFrame = requestAnimationFrame(() => {
      if (this.disposed || this.host.clientWidth < 40 || this.host.clientHeight < 30) return
      this.fitTerminal()
      const { cols, rows } = this.term
      const current = cols + 'x' + rows
      if (this.ready && !this.ended && current !== this.lastSize) {
        this.lastSize = current
        void invoke('terminal_resize', { id: this.id, cols, rows }).catch((e) => {
          if (!this.disposed && !this.ended) note(e)
        })
        this.actions.update()
      }
    })
  }
  write(text: string) {
    if (!text || this.disposed || this.ended) return
    if (/[\r\n]/.test(text)) this.prompted = false
    // Serialize writes so a fast paste cannot overtake preceding keystrokes.
    this.writing = this.writing
      .then(async () => {
        if (this.disposed || this.ended) return
        for (let i = 0; i < text.length; ) {
          let end = Math.min(text.length, i + 12000)
          if (end < text.length && /[\uD800-\uDBFF]/.test(text[end - 1])) end--
          // Numbered, because a request whose answer is lost is sent again.
          const turn = ++this.turn
          await invoke('terminal_write', { id: this.id, turn, text: text.slice(i, end) })
          i = end
        }
      })
      .catch((e) => {
        if (!this.ended && !this.disposed) note(e)
      })
  }
  async paste(text: string) {
    if (!text || this.ended || this.disposed || this.reviewingPaste) return
    if (text.length > 512000) {
      note(t('Divide el texto en partes de menos de 512.000 caracteres.'))
      return
    }
    if (hasBreaks(text)) {
      this.reviewingPaste = true
      try {
        const ok = await confirmDialog(
          t('Revisar antes de pegar'),
          t(
            'Este texto contiene saltos de línea o caracteres de control que podrían ejecutar comandos en la sesión.',
          ),
          t('Pegar texto'),
          text,
          true,
          'action',
        )
        if (!ok || this.ended || this.disposed) return
      } finally {
        this.reviewingPaste = false
      }
    }
    this.term.focus()
    this.term.paste(text)
  }
  pasteImage() {
    if (this.ended || this.disposed || this.reviewingPaste) return
    const key = this.ready && imagePasteKey(this.client)
    if (!key) {
      note(
        this.client?.provider
          ? t('{0} no admite pegar imágenes en la terminal.', providers[this.client.provider])
          : t('El portapapeles tiene una imagen. Abre un agente en esta sesión para pegarla.'),
      )
      return
    }
    this.term.focus()
    this.write(key)
  }
  insert(text: string) {
    const line = safeCommand(text)
    if (!line || !this.ready || this.ended)
      return note(t('Solo se puede insertar una línea en una sesión abierta.'))
    this.term.focus()
    this.term.paste(line)
  }
  settings() {
    const opts = this.state.prefs
    this.term.options.fontSize = opts.fontSize
    this.term.options.scrollback = opts.scrollback
    this.term.options.cursorStyle = opts.cursor
    if (this.term.options.screenReaderMode !== opts.screenReader)
      this.term.options.screenReaderMode = opts.screenReader
    if (!opts.welcome) this.intro?.remove()
    if (this.gl && opts.renderer === 'dom') {
      this.gl.dispose()
      this.gl = undefined
      this.renderer = 'DOM'
    } else if (!this.gl && opts.renderer === 'auto' && this.renderer !== 'WebGL')
      void this.configureRenderer()
    this.scheduleFit()
  }
  clear() {
    this.term.clear()
    this.blocks.forEach((b) => b.marker?.dispose())
    this.blocks = []
    this.intro?.remove()
    this.actions.update()
    this.term.focus()
  }
  dispose() {
    this.disposed = true
    this.selection.abort()
    this.observer.disconnect()
    window.clearTimeout(this.ackTimer)
    window.clearTimeout(this.resumeTimer)
    cancelAnimationFrame(this.resizeFrame)
    if (this.ready) void invoke('terminal_close', { id: this.id }).catch(note)
    this.term.dispose()
    this.root.remove()
    this.blocks.length = 0
  }
}
