import { t } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import {
  Bug,
  Check,
  ChevronDown,
  Columns2,
  Folder,
  History,
  PanelLeft,
  PanelRightOpen,
  PanelTop,
  Plus,
  Search,
  SquareTerminal,
  Terminal,
  X,
} from 'lucide'
import { $, button, confirmDialog, copy, el, empty, ib, icon, note } from './dom.ts'
import { hideAlert, showAlert } from './alerts.ts'
import { agentMenu } from './agent-menu.ts'
import { Folders } from './folders.ts'
import { browseFolders } from './folder-browser.ts'
import { newProject } from './new-project.ts'
import {
  formatTime,
  inheritedFolder,
  markText,
  moveItem,
  orderCommand,
  tabCaption,
  tabMark,
} from './logic.ts'
import { Pane, type Signal } from './pane.ts'
import type { State } from './state.ts'
import type {
  Activity,
  AgentCli,
  Conversation,
  Ended,
  Order,
  Saved,
  SavedPane,
  Settings,
  Shell,
  TerminalClient,
} from './types.ts'
import { dragTabs } from './tab-drag.ts'
import { clipboardIn, Finder, history, openDialog } from './terminal-tools.ts'

type Tab = { root: HTMLElement; panes: Pane[]; active: Pane }
type Start = Pick<SavedPane, 'session'> & { command?: string; delay: number }
type Callbacks = {
  run: (cmd: string) => void
  attach: (text: string, diagnose?: boolean) => void
  changed: () => void
}

export class Workspace {
  private state: State
  private events: Callbacks
  private tabs: Tab[] = []
  private tab?: Tab
  private finder = new Finder()
  private alerted = new Set<number>()
  private folders: Folders
  private tracked = new WeakMap<Pane, string>()
  private host = $('#panes')
  // Nothing is written until the previous list has been read.
  private stored?: string
  private queued = ''
  private saveTimer = 0
  private cancelDrag = dragTabs(
    $('#tabs'),
    (from, to) => this.move(from, to),
    () => this.state.prefs.tabs === 'side',
  )
  private last = el('div', 'last-action')
  private status = el('span', 'session-details')
  private parent = el('span', 'ellipsis')
  private leaf = el('span', 'ellipsis')
  private path = el('span', 'location', this.parent, this.leaf)
  private layout = ib(PanelLeft, '', () => this.execute('sidebar'), 'tabs-layout')
  private folder = button('', () => this.openFolder(), 'folder-picker')
  constructor(state: State, events: Callbacks) {
    this.state = state
    this.events = events
    this.folders = new Folders(state.data.home)
    for (const reached of ['pointerenter', 'focus'])
      this.folder.addEventListener(reached, () => this.describeFolder())
    this.folder.setAttribute('aria-haspopup', 'dialog')
    this.folder.append(icon(Folder, 14), this.path, icon(ChevronDown, 13))
    $('#term-info').append(this.folder, this.status)
    const tabs = $('#tabs')
    new ResizeObserver(() => {
      tabs
        .querySelector('.selected')
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
    }).observe(tabs)
    // A mouse wheel only moves vertically, and the strip has no scrollbar.
    tabs.addEventListener(
      'wheel',
      (e) => {
        if (e.ctrlKey || this.state.prefs.tabs === 'side') return
        const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY
        if (!delta || tabs.scrollWidth <= tabs.clientWidth) return
        e.preventDefault()
        const unit = e.deltaMode === 1 ? 32 : e.deltaMode === 2 ? tabs.clientWidth : 1
        tabs.scrollBy({ left: delta * unit, behavior: 'instant' })
      },
      { passive: false },
    )
    const add = ib(Plus, t('Nueva pestaña · Ctrl + Mayús + T'), () => this.add())
    add.id = 'new-tab'
    $('#add-tab').append(
      el('span', 'tabs-label', t('Sesiones')),
      add,
      ib(ChevronDown, t('Elegir intérprete y carpeta'), () => this.execute('shell')),
      this.layout,
    )
    this.place()
    const split = ib(Columns2, t('Dividir panel · Ctrl + Mayús + D'), () => this.execute('split'))
    split.id = 'split'
    const panel = ib(
      PanelRightOpen,
      t('Abrir asistente · Ctrl + Mayús + A'),
      () => events.run('assistant'),
      'show-assistant',
    )
    $('#session-actions').append(
      this.last,
      ib(History, t('Bloques de comandos · Ctrl + Mayús + H'), () => this.execute('history')),
      ib(Search, t('Buscar · Ctrl + Mayús + F'), () => this.execute('find')),
      split,
      panel,
    )
    window.addEventListener('focus', () => this.seen())
    state.addEventListener('page', () => this.seen())
    state.addEventListener('prefs', (event) => {
      const changes = (event as CustomEvent<Partial<Settings>>).detail
      if ('tabs' in changes) this.place()
      if ('restore' in changes) this.remember()
      if (
        ['renderer', 'fontSize', 'scrollback', 'cursor', 'welcome', 'screenReader'].some(
          (k) => k in changes,
        )
      ) {
        for (const t of this.tabs) for (const p of t.panes) p.settings()
        this.refresh()
      }
    })
  }
  private place() {
    const side = this.state.prefs.tabs === 'side'
    $('#workspace').classList.toggle('side', side)
    const label = t(
      '{0} · Ctrl + Mayús + B',
      side ? t('Pestañas arriba') : t('Pestañas en la barra lateral'),
    )
    this.layout.title = label
    this.layout.setAttribute('aria-label', label)
    this.layout.replaceChildren(icon(side ? PanelTop : PanelLeft))
    this.cancelDrag()
  }
  updateSessions(
    names: Record<number, string>,
    clients: Record<number, TerminalClient>,
    activity: Record<number, Activity>,
    ended: Ended[],
    sessions: Record<number, Conversation | null>,
  ) {
    for (const tab of this.tabs)
      for (const p of tab.panes) {
        p.setSession(names[p.id] ?? '', clients[p.id], sessions[p.id])
        p.setActivity(
          activity[p.id] ?? 'idle',
          ended.filter((e) => e.pane === p.id),
        )
      }
    this.remember()
  }
  private layoutNow(): Saved {
    if (!this.state.prefs.restore) return { tabs: [], selected: 0 }
    return {
      tabs: this.tabs.map((t) => ({
        panes: t.panes.map((p) => ({ shell: p.shell.id, folder: p.cwd, session: p.session })),
        active: t.panes.indexOf(t.active),
      })),
      selected: Math.max(0, this.tab ? this.tabs.indexOf(this.tab) : 0),
    }
  }
  // Wait for changes to settle. When Windows shuts down it stops the agents
  // before Nexo, and their last prompt must not replace the conversation.
  private remember() {
    if (this.stored === undefined) return
    const next = JSON.stringify(this.layoutNow())
    if (next === this.queued) return
    this.queued = next
    window.clearTimeout(this.saveTimer)
    this.saveTimer = window.setTimeout(() => void this.saveNow().catch(note), 3000)
  }
  async saveNow() {
    window.clearTimeout(this.saveTimer)
    if (this.stored === undefined) return
    const saved = this.layoutNow()
    const next = JSON.stringify(saved)
    this.queued = next
    if (next === this.stored) return
    await invoke('save_sessions', { saved })
    this.stored = next
  }
  async restore() {
    try {
      const saved = this.state.prefs.restore ? await invoke<Saved | null>('saved_sessions') : null
      this.open(saved?.tabs ?? [], saved?.selected ?? 0)
    } catch (e) {
      note(e)
    }
    this.stored = ''
    if (!this.tabs.length) this.add()
    this.remember()
  }
  private open(tabs: Saved['tabs'], selected: number) {
    // Up to 16 agents would compete for the processor. Start the visible one
    // first and the rest one by one.
    let turn = 1
    const opened = tabs.map((t, i) => {
      const count = this.tabs.length
      for (const [n, pane] of t.panes.entries()) {
        const shell = this.state.data.shells.some((s) => s.id === pane.shell)
        const delay = i === selected ? 0 : 900 * turn++
        // Without its interpreter, open the default one in the same folder.
        this.add(shell ? pane.shell : undefined, pane.folder, n > 0, { session: pane.session, delay })
      }
      const tab = this.tabs[count]
      if (tab?.panes[t.active]) tab.active = tab.panes[t.active]
      return tab
    })
    const tab = opened[selected] ?? this.tabs[0]
    if (tab) this.focusTab(tab)
  }
  private visible(tab: Tab) {
    return this.tab === tab && this.state.page === 'terminal' && document.hasFocus()
  }
  // Opening a session reads its result. A pending question stays marked.
  private seen() {
    if (!this.tab || !this.visible(this.tab)) return
    for (const p of this.tab.panes) {
      p.unread = ''
      this.dismiss(p)
    }
    this.mark(this.tab)
  }
  private dismiss(p: Pane) {
    hideAlert(p.id)
    if (this.alerted.delete(p.id)) void invoke('dismiss_alert', { pane: p.id })
  }
  private signal(tab: Tab, p: Pane, kind: Signal, delivered: boolean) {
    if (this.visible(tab)) return
    if (kind !== 'waiting') p.unread = kind === 'error' ? 'error' : 'done'
    this.mark(tab)
    if (!this.state.prefs.notify) return
    const heading =
      p.agent +
      {
        waiting: t(' espera tu respuesta'),
        done: t(' ha terminado'),
        error: t(' ha fallado'),
        bell: t(' te avisa'),
      }[kind]
    showAlert(p.id, kind, heading, p.title, () => this.reveal(p.id))
    if (document.hasFocus()) return
    this.alerted.add(p.id)
    // DeskWidgets already shows the turns it has accepted.
    void invoke('agent_alert', {
      pane: p.id,
      heading,
      title: p.title,
      waiting: kind === 'waiting',
      toast: !delivered,
    }).catch(note)
  }
  reveal(id: number) {
    const tab = this.tabs.find((t) => t.panes.some((p) => p.id === id))
    if (!tab) return
    tab.active = tab.panes.find((p) => p.id === id)!
    if (this.state.page !== 'terminal') this.state.show('terminal')
    this.focusTab(tab)
  }
  private mark(tab: Tab) {
    const row = $('#tabs').children[this.tabs.indexOf(tab)] as HTMLElement | undefined
    if (!row) return
    const mark = tabMark(tab.panes)
    if (row.dataset.mark === mark) return
    row.dataset.mark = mark
    row.querySelector('.tab-state')!.textContent = markText[mark]
    this.label(row.querySelector<HTMLButtonElement>('.tab-name')!, tab.active, this.tabs.indexOf(tab))
  }
  get active() {
    return this.tab?.active
  }
  get liveCount() {
    return this.tabs.flatMap((t) => t.panes).filter((p) => !p.ended).length
  }
  get room() {
    return 16 - this.liveCount
  }
  private hasRoom() {
    if (this.liveCount < 16) return true
    note(t('Se permiten hasta 16 sesiones abiertas.'))
    return false
  }
  private openFolder() {
    const current = this.active?.cwd ?? ''
    const dialog = this.folders.show(
      current,
      !!this.active?.free,
      (path, fresh) => this.goTo(path, fresh),
      () => this.pickFolder(),
      () => this.createProject(),
    )
    dialog.addEventListener('close', () => this.leaveFolder())
  }
  private createProject() {
    if (!this.hasRoom()) return
    newProject(
      this.here,
      this.folders.list,
      this.state.data.home,
      (path) => this.goTo(path, true),
      () => this.leaveFolder(),
    )
  }
  private leaveFolder() {
    if (this.state.page === 'terminal' && this.active && !$('#workspace').inert) this.focus()
    else this.folder.focus()
  }
  private pickFolder() {
    const here = !!this.active?.free
    if (!here && !this.hasRoom()) return
    browseFolders(
      here ? t('Cambiar la carpeta de esta pestaña') : t('Abrir carpeta en una pestaña nueva'),
      here ? t('Cambiar carpeta') : t('Abrir en Terminal'),
      this.here || this.state.data.home,
      this.folders.list,
      this.state.data.home,
      (path) => this.goTo(path, !here, here),
      () => this.leaveFolder(),
    )
  }
  private goTo(path: string, fresh: boolean, announced = false) {
    const pane = this.active
    if (this.state.page !== 'terminal') this.state.show('terminal')
    if ($('#workspace').inert) this.events.run('assistant')
    if (!fresh && pane?.free) {
      if (path === pane.cwd || pane.changeFolder(path)) return
    }
    // Without a free prompt, start a separate process with a literal cwd.
    // The current PTY may be running an agent.
    if (announced) note(t('La sesión ya no está libre. La carpeta se abre en una pestaña nueva.'))
    this.add(pane?.shell.id, path)
  }
  // A folder counts once the session stays in it, not while passing through.
  private track(p: Pane, restored = false) {
    const cwd = p.cwd
    if (!p.ready || p.ended || this.tracked.get(p) === cwd) return
    const first = !this.tracked.has(p)
    this.tracked.set(p, cwd)
    window.setTimeout(() => {
      if (p.cwd === cwd && !p.ended) this.folders.visit(cwd, restored && first)
    }, 2000)
  }
  private create(
    tab: Tab,
    shell: Shell,
    folder: string,
    show: boolean,
    restored?: Start,
    fallback?: string,
  ) {
    const p: Pane = new Pane(
      this.state,
      shell,
      folder,
      {
        activate: () => {
          if (this.active !== p) {
            this.finder.close(false)
            tab.active = p
            this.focusTab(tab, false)
          }
        },
        again: () => {
          this.remove(tab, p)
          this.add(shell.id, /^[a-z]:\\/i.test(p.cwd) ? p.cwd : folder)
        },
        close: () => void this.close(tab, p),
        rename: () => {
          if (tab.active !== p) return
          const index = this.tabs.indexOf(tab)
          const b = $('#tabs').querySelector<HTMLButtonElement>('[data-index="' + (index + 1) + '"]')
          if (b) {
            // Do not bring the tab back if the user has scrolled away from it.
            const strip = $('#tabs').getBoundingClientRect()
            const box = b.getBoundingClientRect()
            const shown = box.left < strip.right && box.right > strip.left
            this.label(b, p, index)
            if (shown && this.active === p && this.state.page === 'terminal')
              b.parentElement?.scrollIntoView({
                block: 'nearest',
                inline: 'nearest',
                behavior: 'instant',
              })
          }
        },
        marked: () => {
          if (p.activity !== 'waiting' && !p.unread) this.dismiss(p)
          p.root.dataset.mark = tabMark([p])
          this.mark(tab)
        },
        signal: (kind, delivered) => this.signal(tab, p, kind, delivered),
        update: () => {
          if (this.active === p) this.refresh()
          this.track(p, !!restored && !restored.command)
          this.remember()
        },
        run: (cmd) => this.events.run(cmd),
        menu: (x, y) => void this.openMenu(p, x, y).catch(note),
      },
      show,
      restored,
      fallback,
    )
    tab.panes.push(p)
    tab.active = p
    tab.root.append(p.root)
    this.focusTab(tab, false)
    p.mount()
    p.term.focus()
  }
  private async openMenu(p: Pane, x: number, y: number) {
    const agents = await invoke<AgentCli[]>('agent_clis')
    // The session may have been closed or hidden while the PATH was read.
    if (this.active !== p || this.state.page !== 'terminal' || document.querySelector('dialog[open]'))
      return
    agentMenu(agents, x, y, {
      here: p.free,
      launch: (command, fresh) => this.launch(p, command, fresh),
      copy: p.term.hasSelection() ? () => this.execute('copy') : undefined,
      paste: p.ended ? undefined : () => this.execute('paste'),
      closed: () => {
        if (this.active === p && !document.querySelector('dialog[open],.agent-menu')) p.term.focus()
      },
    })
  }
  private launch(p: Pane, command: string, fresh: boolean) {
    if (!fresh && p.launch(command)) return
    // The agents are Windows programs. WSL would look for them in Linux.
    const shell = p.shell.id === 'wsl' ? 'powershell' : p.shell.id
    this.add(shell, undefined, false, { command, delay: 0 })
  }
  private get here() {
    return inheritedFolder(this.active, this.state.prefs.startupFolder)
  }
  /** Without a folder, the session opens in that of the selected one. */
  add(id = this.state.prefs.shell, folder?: string, split = false, restored?: Start) {
    const fallback = folder === undefined ? this.state.prefs.startupFolder : undefined
    folder ??= this.here
    const shell = this.state.data.shells.find((s) => s.id === id)
    if (!shell) {
      note(t('No se encontró el intérprete. Revisa los ajustes.'))
      return
    }
    if (!this.hasRoom()) return
    if (split && this.tab) {
      if (this.tab.panes.length === 2) {
        note(t('Esta pestaña ya tiene dos paneles.'))
        return
      }
      this.tab.root.classList.add('split')
      this.create(this.tab, shell, folder, false, restored, fallback)
      return
    }
    this.host.querySelector('.empty')?.remove()
    const root = el('div', 'tab-panes')
    this.host.append(root)
    const tab = { root, panes: [] } as unknown as Tab
    this.tabs.push(tab)
    this.create(tab, shell, folder, !restored, restored, fallback)
  }
  // Windows PowerShell is always present, and the text is prepared for it.
  order(order: Order) {
    const command = orderCommand(order, this.state.prefs.orderMode)
    if (!command || !this.hasRoom()) return false
    if (this.state.page !== 'terminal') this.state.show('terminal')
    if ($('#workspace').inert) this.events.run('assistant')
    this.add('powershell', order.folder, false, { command, delay: 0 })
    return true
  }
  private focusTab(tab: Tab, focus = true) {
    this.finder.close(false)
    this.tab = tab
    for (const t of this.tabs) t.root.hidden = t !== tab
    for (const p of tab.panes) {
      p.root.classList.toggle('active', p === tab.active)
      p.scheduleFit()
    }
    this.drawTabs()
    this.seen()
    if (focus) tab.active.term.focus()
    this.refresh()
    this.remember()
    this.events.changed()
  }
  focus() {
    this.active?.term.focus()
    for (const p of this.tab?.panes ?? []) p.scheduleFit()
  }
  private label(button: HTMLButtonElement, pane: Pane, index: number) {
    const name = pane.title
    const state = markText[tabMark(this.tabs[index].panes)]
    button.querySelector('.tab-title')!.textContent = tabCaption(name)
    button.title = state ? name + '\n' + state : name
    button.setAttribute(
      'aria-label',
      t('Pestaña {0} · {1}{2}', index + 1, name, state ? ' · ' + state : ''),
    )
  }
  private move(from: number, to: number) {
    const tab = this.tabs[from]
    if (!tab || !this.tabs[to]) return
    this.tabs = moveItem(this.tabs, from, to)
    this.focusTab(tab)
  }
  private drawTabs() {
    this.cancelDrag()
    const tabs = $('#tabs')
    tabs.replaceChildren(
      ...this.tabs.map((tab, i) => {
        const select = button('', () => this.focusTab(tab), 'tab-name', Terminal)
        const mark = tabMark(tab.panes)
        select.append(
          el('span', 'tab-text', el('span', 'tab-title'), el('small', 'tab-state', markText[mark])),
        )
        this.label(select, tab.active, i)
        select.setAttribute('aria-pressed', String(tab === this.tab))
        select.dataset.index = String(i + 1)
        if (tab.panes.length === 2) select.append(icon(Columns2, 14))
        const close = ib(X, t('Cerrar pestaña {0}', i + 1), () => this.close(tab))
        const row = el('div', 'tab' + (this.tab === tab ? ' selected' : ''), select, close)
        row.dataset.mark = mark
        row.onauxclick = (e) => {
          if (e.button === 1) void this.close(tab)
        }
        return row
      }),
    )
    tabs.querySelector('.selected')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
  // Typing does not refresh the bar, so this also runs when the button is reached.
  private describeFolder() {
    const p = this.active
    const kind =
      p && ['powershell', 'pwsh'].includes(p.shell.id) ? t('Carpeta actual') : t('Carpeta inicial')
    const action = p?.free
      ? t('Cambiar la carpeta de esta pestaña')
      : t('Abrir carpeta en una pestaña nueva{0}', p ? t(' de {0}', p.shell.name) : '')
    this.folder.title = t('{0}{1} · Ctrl + Mayús + O', p ? kind + ' · ' + p.cwd + '\n' : '', action)
    this.folder.setAttribute('aria-label', p ? action + '. ' + kind + ' ' + p.cwd : action)
  }
  private refresh() {
    const p = this.active
    this.last.replaceChildren()
    const path = p?.cwd || t('Abrir carpeta')
    const cut = Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/'))
    this.parent.textContent = cut > 0 ? path.slice(0, cut) : ''
    this.leaf.textContent = cut > 0 ? path.slice(cut) : path
    this.describeFolder()
    if (!p) {
      this.status.replaceChildren()
      return
    }
    const recent = p.blocks[0]
    if (recent) {
      const action = recent.error
        ? button(
            t('Diagnosticar'),
            () => this.events.attach([recent.command, recent.output].filter(Boolean).join('\n'), true),
            'last-failed',
            Bug,
            t('Preparar diagnóstico del último error'),
          )
        : button(
            formatTime(recent.duration),
            () => this.execute('history'),
            'last-success',
            Check,
            t('Último comando completado. Ver bloques.'),
          )
      this.last.append(action)
    }
    const dims = el('span', 'dimensions', `${p.term.cols} × ${p.term.rows}`)
    this.status.replaceChildren(
      el('span', 'status-sep'),
      el('span', 'status-shell', p.shell.name),
      dims,
      el('span', 'renderer', p.ended ? t('Finalizada') : p.ready ? p.renderer : t('Iniciando…')),
    )
  }
  private async close(tab: Tab, pane?: Pane) {
    const living = pane ? !pane.ended : tab.panes.some((p) => !p.ended)
    if (
      living &&
      this.state.prefs.confirmClose &&
      !(await confirmDialog(
        pane ? t('Cerrar panel') : t('Cerrar pestaña'),
        t('Se terminarán los procesos de esta sesión y se descartarán sus bloques de comandos.'),
        t('Cerrar sesión'),
        undefined,
        true,
      ))
    )
      return
    this.remove(tab, pane)
  }
  private remove(tab: Tab, pane?: Pane) {
    const index = this.tabs.indexOf(tab)
    if (index < 0) return
    this.finder.close(false)
    const targets = pane ? [pane] : tab.panes
    targets.forEach((p) => {
      p.dispose()
      this.dismiss(p)
    })
    tab.panes = tab.panes.filter((p) => !targets.includes(p))
    if (!tab.panes.length) {
      tab.root.remove()
      this.tabs.splice(index, 1)
      if (this.tab === tab) this.tab = this.tabs[Math.min(index, this.tabs.length - 1)]
    } else {
      tab.active = tab.panes[0]
      tab.root.classList.remove('split')
    }
    if (this.tab) {
      this.focusTab(this.tab)
      return
    }
    this.drawTabs()
    this.refresh()
    this.remember()
    this.host.append(
      empty(
        t('Abre una terminal'),
        t('Elige el intérprete y la carpeta de trabajo para empezar.'),
        SquareTerminal,
        button(t('Nueva sesión'), () => this.execute('shell'), 'primary', Plus),
      ),
    )
    this.events.changed()
  }
  execute(cmd: string) {
    const p = this.active
    switch (cmd) {
      case 'new':
        this.add()
        break
      case 'shell':
        openDialog(this.state, this.here, (s, folder) => this.add(s, folder))
        break
      case 'launch':
        if (p) {
          const box = p.host.getBoundingClientRect()
          void this.openMenu(p, box.left + 24, box.top + 24).catch(note)
        } else this.add()
        break
      case 'folders':
        this.openFolder()
        break
      case 'project':
        this.createProject()
        break
      case 'split':
        this.add(p?.shell.id, undefined, true)
        break
      case 'close':
        if (this.tab) void this.close(this.tab, p)
        break
      case 'sidebar':
        this.state.save({ tabs: this.state.prefs.tabs === 'side' ? 'top' : 'side' })
        this.focus()
        break
      case 'close-tab':
        if (this.tab) void this.close(this.tab)
        break
      case 'history':
        if (p) history(p, this.events.attach)
        break
      case 'find':
        if (p) this.finder.open(p)
        break
      case 'paste':
        if (p) void clipboardIn(p)
        break
      case 'copy':
        if (p?.term.hasSelection()) void copy(p.term.getSelection()).catch(note)
        else note(t('Selecciona el texto que quieras copiar.'))
        break
      case 'clear':
        p?.clear()
        break
      case 'next':
      case 'previous':
        if (this.tab)
          this.focusTab(
            this.tabs[
              (this.tabs.indexOf(this.tab) + (cmd === 'next' ? 1 : -1) + this.tabs.length) %
                this.tabs.length
            ],
          )
        break
      case 'move-left':
      case 'move-right':
        if (this.tab) {
          const from = this.tabs.indexOf(this.tab)
          this.move(from, from + (cmd === 'move-left' ? -1 : 1))
        }
        break
      case 'normal':
      case 'bigger':
      case 'smaller':
        this.state.save({
          fontSize:
            cmd === 'normal'
              ? 14
              : Math.min(24, Math.max(11, this.state.prefs.fontSize + (cmd === 'bigger' ? 1 : -1))),
        })
        break
    }
  }
}
