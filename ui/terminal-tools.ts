import { t } from './i18n.ts'
import {
  ArrowDown,
  ArrowUp,
  ArrowUpRight,
  Bug,
  Check,
  ChevronRight,
  Clipboard,
  Clock3,
  CornerDownLeft,
  Folder,
  History,
  Search,
  SquareTerminal,
  X,
} from 'lucide'
import { $, button, copy, el, empty, ib, icon, modal, note, select } from './dom.ts'
import { formatTime, queryMatch, safeCommand } from './logic.ts'
import type { State } from './state.ts'
import type { Block, Pane } from './pane.ts'

export function openDialog(state: State, folder: string, open: (shell: string, folder: string) => void) {
  const { dialog, body } = modal(t('Nueva sesión'), 'session-dialog')
  const shell = select(
    t('Intérprete'),
    state.data.shells.map((s) => [s.id, s.name]),
    state.prefs.shell,
    () => {},
  )
  const path = el('input')
  path.placeholder = state.data.home
  path.value = folder
  path.spellcheck = false
  path.autocomplete = 'off'
  const form = el(
    'form',
    'fields',
    el('label', 'field', t('Intérprete'), shell),
    el('label', 'field', t('Carpeta inicial'), path),
  )
  const submit = el('button', 'primary', icon(ArrowUpRight), t('Abrir terminal'))
  form.append(
    el(
      'div',
      'dialog-actions',
      button(t('Cancelar'), () => dialog.close(), 'secondary'),
      submit,
    ),
  )
  form.onsubmit = (e) => {
    e.preventDefault()
    dialog.close()
    open(shell.value, path.value.trim())
  }
  body.append(form)
  dialog.showModal()
  shell.focus()
}
export class Finder {
  box = $('#searchbar')
  field = el('input')
  count = el('span', 'find-count')
  pane?: Pane
  private subscription?: { dispose: () => void }
  constructor() {
    this.field.placeholder = t('Buscar en la sesión')
    this.field.setAttribute('aria-label', t('Buscar en la sesión'))
    this.field.oninput = () => this.go(1, true)
    this.field.onkeydown = (e) => {
      if (e.key === 'Escape') {
        e.preventDefault()
        this.close()
      }
      if (e.key === 'Enter') {
        e.preventDefault()
        this.go(e.shiftKey ? -1 : 1)
      }
    }
    this.box.append(
      icon(Search),
      this.field,
      this.count,
      ib(ArrowUp, t('Coincidencia anterior'), () => this.go(-1)),
      ib(ArrowDown, t('Coincidencia siguiente'), () => this.go(1)),
      ib(X, t('Cerrar búsqueda'), () => this.close()),
    )
  }
  open(pane: Pane) {
    this.close(false)
    this.pane = pane
    this.box.hidden = false
    this.field.value = pane.term.getSelection().split('\n')[0].slice(0, 200) || this.field.value
    this.subscription = pane.search.onDidChangeResults((e) => {
      this.count.textContent = e.resultCount
        ? `${Math.max(e.resultIndex + 1, 0)}/${e.resultCount}`
        : '0/0'
    })
    this.field.focus()
    this.field.select()
    this.go(1, true)
  }
  close(focus = true) {
    this.box.hidden = true
    this.subscription?.dispose()
    this.pane?.search.clearDecorations()
    if (focus) this.pane?.term.focus()
    this.count.textContent = ''
    this.pane = undefined
  }
  go(direction: number, incremental = false) {
    if (!this.pane) return
    if (!this.field.value) {
      this.pane.search.clearDecorations()
      this.count.textContent = ''
      return
    }
    const opts = {
      incremental,
      decorations: {
        matchBackground: '#554827',
        matchOverviewRuler: '#ebbe6c',
        activeMatchBackground: '#23735a',
        activeMatchColorOverviewRuler: '#93e8c1',
      },
    }
    this.pane.search[direction < 0 ? 'findPrevious' : 'findNext'](this.field.value, opts)
  }
}

export function history(pane: Pane, attach: (text: string, diagnose?: boolean) => void) {
  const { dialog, body } = modal(t('Bloques de comandos'), 'history-dialog')
  const search = el('input')
  search.placeholder = t('Filtrar comandos')
  search.setAttribute('aria-label', t('Filtrar comandos'))
  const list = el('div', 'block-list')
  const draw = (b: Block) => {
    const info = el(
      'div',
      'block-info',
      icon(b.error ? X : Check, 14),
      el('span', b.error ? 'bad' : 'good', b.error ? 'Error' : t('Completado')),
      icon(Clock3, 13),
      formatTime(b.duration),
      el('span', 'spacer'),
      icon(Folder, 13),
      el('span', 'ellipsis', b.cwd),
    )
    const actions = el(
      'div',
      'row-actions',
      ib(Clipboard, t('Copiar comando'), () => copy(b.command)),
      ib(ArrowUpRight, t('Adjuntar al asistente'), () => {
        dialog.close()
        attach([b.command, b.output].filter(Boolean).join('\n'))
      }),
    )
    if (safeCommand(b.command))
      actions.append(
        ib(CornerDownLeft, t('Insertar sin ejecutar'), () => {
          dialog.close()
          pane.insert(b.command)
        }),
      )
    const command = el(
      'div',
      'block-command',
      icon(ChevronRight, 16),
      el('code', '', b.command),
      actions,
    )
    const details = el(
      'details',
      '',
      el('summary', '', b.partial ? t('Ver salida parcial') : t('Ver salida')),
      el('pre', '', b.output),
    )
    const diagnose =
      b.error &&
      button(
        t('Diagnosticar'),
        () => {
          dialog.close()
          attach([b.command, b.output].filter(Boolean).join('\n'), true)
        },
        'mini block-debug',
        Bug,
      )
    return el('article', 'block', info, command, b.output && details, diagnose)
  }
  function filter() {
    list.replaceChildren(...pane.blocks.filter((b) => queryMatch(b.command, search.value)).map(draw))
    if (!list.childElementCount)
      list.append(empty(t('Sin coincidencias'), t('Prueba con otra parte del comando.'), Search))
  }
  if (pane.blocks.length) {
    search.oninput = filter
    body.append(search, list)
    filter()
  } else {
    const supported = ['powershell', 'pwsh'].includes(pane.shell.id)
    body.append(
      empty(
        supported ? t('Todavía no hay comandos') : t('Historial por bloques en PowerShell'),
        supported
          ? t('Después de ejecutar un comando aparecerán aquí la salida, el estado y la duración.')
          : t('Puedes seleccionar texto de esta consola para adjuntarlo al asistente.'),
        supported ? History : SquareTerminal,
      ),
    )
  }
  body.append(el('p', 'footnote', t('Estos bloques se descartan al cerrar la sesión.')))
  dialog.showModal()
  if (pane.blocks.length) search.focus()
}

export async function clipboardIn(pane: Pane) {
  try {
    const text = await navigator.clipboard.readText()
    if (text) return await pane.paste(text)
    const items = await navigator.clipboard.read()
    if (items.some((item) => item.types.some((type) => type.startsWith('image/')))) pane.pasteImage()
  } catch {
    note(t('No se pudo leer el portapapeles. Prueba con Mayús + Insert.'))
  }
}
