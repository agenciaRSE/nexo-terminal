import { invoke } from '@tauri-apps/api/core'
import {
  Bug,
  Check,
  ChevronDown,
  Columns2,
  Folder,
  History,
  PanelRightOpen,
  Plus,
  Search,
  SquareTerminal,
  Terminal,
  X,
} from 'lucide'
import { $, button, confirmDialog, copy, el, empty, ib, icon, note } from './dom.ts'
import { formatTime, moveItem, tabCaption } from './logic.ts'
import { Pane } from './pane.ts'
import type { State } from './state.ts'
import type { Settings, Shell, TerminalClient } from './types.ts'
import { dragTabs } from './tab-drag.ts'
import { clipboardIn, Finder, history, openDialog } from './terminal-tools.ts'

type Tab = { root: HTMLElement; panes: Pane[]; active: Pane }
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
  private host = $('#panes')
  private cancelDrag = dragTabs($('#tabs'), (from, to) => this.move(from, to))
  private last = el('div', 'last-action')
  private status = el('span', 'session-details')
  private parent = el('span', 'ellipsis')
  private leaf = el('span', 'ellipsis')
  private path = el('span', 'location', this.parent, this.leaf)
  private folder = button('', () => this.openFolder(), 'folder-picker')
  constructor(state: State, events: Callbacks) {
    this.state = state
    this.events = events
    this.folder.setAttribute('aria-haspopup', 'dialog')
    this.folder.append(icon(Folder, 14), this.path, icon(ChevronDown, 13))
    $('#term-info').append(this.folder, this.status)
    const tabs = $('#tabs')
    new ResizeObserver(() => {
      tabs
        .querySelector('.selected')
        ?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
    }).observe(tabs)
    const add = ib(Plus, 'Nueva pestaña · Ctrl + Mayús + T', () => this.add())
    add.id = 'new-tab'
    $('#add-tab').append(
      add,
      ib(ChevronDown, 'Elegir intérprete y carpeta', () => this.execute('shell')),
    )
    const split = ib(Columns2, 'Dividir panel · Ctrl + Mayús + D', () => this.execute('split'))
    split.id = 'split'
    const panel = ib(
      PanelRightOpen,
      'Abrir asistente · Ctrl + Mayús + A',
      () => events.run('assistant'),
      'show-assistant',
    )
    $('#session-actions').append(
      this.last,
      ib(History, 'Bloques de comandos · Ctrl + Mayús + H', () => this.execute('history')),
      ib(Search, 'Buscar · Ctrl + Mayús + F', () => this.execute('find')),
      split,
      panel,
    )
    state.addEventListener('prefs', (event) => {
      const changes = (event as CustomEvent<Partial<Settings>>).detail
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
  updateSessions(names: Record<number, string>, clients: Record<number, TerminalClient>) {
    for (const tab of this.tabs)
      for (const p of tab.panes) p.setSession(names[p.id] ?? '', clients[p.id])
  }
  get active() {
    return this.tab?.active
  }
  get liveCount() {
    return this.tabs.flatMap((t) => t.panes).filter((p) => !p.ended).length
  }
  private hasRoom() {
    if (this.liveCount < 16) return true
    note('Se permiten hasta 16 sesiones abiertas.')
    return false
  }
  private async openFolder() {
    if (this.folder.disabled || !this.hasRoom()) return
    const pane = this.active
    const current = pane?.cwd || this.state.prefs.startupFolder || this.state.data.home
    this.folder.disabled = true
    try {
      const path = await invoke<string | null>('pick_folder', { current })
      if (!path) return
      if (this.state.page !== 'terminal') this.state.show('terminal')
      if ($('#workspace').inert) this.events.run('assistant')
      // Start a separate process with a literal cwd. The current PTY may be running an agent.
      this.add(pane?.shell.id, path)
    } finally {
      this.folder.disabled = false
      if (this.state.page === 'terminal' && this.active && !$('#workspace').inert) this.focus()
      else this.folder.focus()
    }
  }
  private create(tab: Tab, shell: Shell, folder: string, show: boolean) {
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
          this.add(shell.id, folder)
        },
        close: () => void this.close(tab, p),
        rename: () => {
          if (tab.active !== p) return
          const index = this.tabs.indexOf(tab)
          const b = $('#tabs').querySelector<HTMLButtonElement>('[data-index="' + (index + 1) + '"]')
          if (b) {
            this.label(b, p, index)
            if (this.active === p && this.state.page === 'terminal')
              b.parentElement?.scrollIntoView({
                block: 'nearest',
                inline: 'nearest',
                behavior: 'instant',
              })
          }
        },
        update: () => {
          if (this.active === p) this.refresh()
        },
        run: (cmd) => this.events.run(cmd),
      },
      show,
    )
    tab.panes.push(p)
    tab.active = p
    tab.root.append(p.root)
    this.focusTab(tab, false)
    p.mount()
    p.term.focus()
  }
  add(id = this.state.prefs.shell, folder = this.state.prefs.startupFolder, split = false) {
    const shell = this.state.data.shells.find((s) => s.id === id)
    if (!shell) {
      note('No se encontró el intérprete. Revisa los ajustes.')
      return
    }
    if (!this.hasRoom()) return
    if (split && this.tab) {
      if (this.tab.panes.length === 2) {
        note('Esta pestaña ya tiene dos paneles.')
        return
      }
      this.tab.root.classList.add('split')
      this.create(this.tab, shell, folder, false)
      return
    }
    this.host.querySelector('.empty')?.remove()
    const root = el('div', 'tab-panes')
    this.host.append(root)
    const tab = { root, panes: [] } as unknown as Tab
    this.tabs.push(tab)
    this.create(tab, shell, folder, true)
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
    if (focus) tab.active.term.focus()
    this.refresh()
    this.events.changed()
  }
  focus() {
    this.active?.term.focus()
    for (const p of this.tab?.panes ?? []) p.scheduleFit()
  }
  private label(button: HTMLButtonElement, pane: Pane, index: number) {
    const name = pane.title
    button.querySelector('span')!.textContent = tabCaption(name)
    button.title = name
    button.setAttribute('aria-label', 'Pestaña ' + (index + 1) + ' · ' + name)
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
      ...this.tabs.map((t, i) => {
        const select = button(t.active.title, () => this.focusTab(t), 'tab-name', Terminal)
        this.label(select, t.active, i)
        select.setAttribute('aria-pressed', String(t === this.tab))
        select.dataset.index = String(i + 1)
        if (t.panes.length === 2) select.append(icon(Columns2, 14))
        const close = ib(X, 'Cerrar pestaña ' + (i + 1), () => this.close(t))
        const row = el('div', 'tab' + (this.tab === t ? ' selected' : ''), select, close)
        row.onauxclick = (e) => {
          if (e.button === 1) void this.close(t)
        }
        return row
      }),
    )
    tabs.querySelector('.selected')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
  private refresh() {
    const p = this.active
    this.last.replaceChildren()
    const kind = p && ['powershell', 'pwsh'].includes(p.shell.id) ? 'Carpeta actual' : 'Carpeta inicial'
    const action = 'Abrir carpeta en una pestaña nueva' + (p ? ' de ' + p.shell.name : '')
    const path = p?.cwd || 'Abrir carpeta'
    const cut = Math.max(path.lastIndexOf('\\'), path.lastIndexOf('/'))
    this.parent.textContent = cut > 0 ? path.slice(0, cut) : ''
    this.leaf.textContent = cut > 0 ? path.slice(cut) : path
    this.folder.title = p ? kind + ' · ' + p.cwd + '\n' + action : action
    this.folder.setAttribute('aria-label', p ? action + '. ' + kind + ' ' + p.cwd : action)
    if (!p) {
      this.status.replaceChildren()
      return
    }
    const recent = p.blocks[0]
    if (recent) {
      const action = recent.error
        ? button(
            'Diagnosticar',
            () => this.events.attach([recent.command, recent.output].filter(Boolean).join('\n'), true),
            'last-failed',
            Bug,
            'Preparar diagnóstico del último error',
          )
        : button(
            formatTime(recent.duration),
            () => this.execute('history'),
            'last-success',
            Check,
            'Último comando completado. Ver bloques.',
          )
      this.last.append(action)
    }
    const dims = el('span', 'dimensions', `${p.term.cols} × ${p.term.rows}`)
    this.status.replaceChildren(
      el('span', 'status-sep'),
      el('span', 'status-shell', p.shell.name),
      dims,
      el('span', 'renderer', p.ended ? 'Finalizada' : p.ready ? p.renderer : 'Iniciando…'),
    )
  }
  private async close(t: Tab, pane?: Pane) {
    const living = pane ? !pane.ended : t.panes.some((p) => !p.ended)
    if (
      living &&
      this.state.prefs.confirmClose &&
      !(await confirmDialog(
        pane ? 'Cerrar panel' : 'Cerrar pestaña',
        'Se terminarán los procesos de esta sesión y se descartarán sus bloques de comandos.',
        'Cerrar sesión',
        undefined,
        true,
      ))
    )
      return
    this.remove(t, pane)
  }
  private remove(t: Tab, pane?: Pane) {
    const index = this.tabs.indexOf(t)
    if (index < 0) return
    this.finder.close(false)
    const targets = pane ? [pane] : t.panes
    targets.forEach((p) => p.dispose())
    t.panes = t.panes.filter((p) => !targets.includes(p))
    if (!t.panes.length) {
      t.root.remove()
      this.tabs.splice(index, 1)
      if (this.tab === t) this.tab = this.tabs[Math.min(index, this.tabs.length - 1)]
    } else {
      t.active = t.panes[0]
      t.root.classList.remove('split')
    }
    if (this.tab) {
      this.focusTab(this.tab)
      return
    }
    this.drawTabs()
    this.refresh()
    this.host.append(
      empty(
        'Abre una terminal',
        'Elige el intérprete y la carpeta de trabajo para empezar.',
        SquareTerminal,
        button('Nueva sesión', () => this.execute('shell'), 'primary', Plus),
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
        openDialog(this.state, (s, folder) => this.add(s, folder))
        break
      case 'split':
        this.add(p?.shell.id ?? this.state.prefs.shell, this.state.prefs.startupFolder, true)
        break
      case 'close':
        if (this.tab) void this.close(this.tab, p)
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
        else note('Selecciona el texto que quieras copiar.')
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
