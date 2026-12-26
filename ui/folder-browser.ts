import { t, tr } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { ArrowUp, Check, Folder, FolderPlus, HardDrive, Search } from 'lucide'
import { button, el, ib, icon, modal, note, waiting } from './dom.ts'
import { folderKey, projectPlaces, queryMatch, splitFolder } from './logic.ts'

type Listing = { path: string; parent: string | null; folders: string[] }

/** Chooses a folder without the Windows dialog, which other programs can freeze. */
export function browseFolders(
  title: string,
  action: string,
  start: string,
  recent: string[],
  home: string,
  choose: (path: string) => void,
  closed: () => void,
) {
  const { dialog, body } = modal(title, 'browser-dialog')
  let shown: Listing = { path: '', parent: null, folders: [] }
  let turn = 0
  let selected = 0
  let rows: HTMLButtonElement[] = []
  const field = (label: string) => {
    const input = el('input')
    input.setAttribute('aria-label', label)
    input.spellcheck = false
    input.autocomplete = 'off'
    return input
  }
  const path = field(t('Ruta de la carpeta'))
  const query = field(t('Filtrar carpetas'))
  query.placeholder = t('Filtrar…')
  const name = field(t('Nombre de la carpeta nueva'))
  name.placeholder = t('Nombre de la carpeta nueva')
  const list = el('div', 'results')
  const problem = el('p', 'project-problem')
  problem.setAttribute('role', 'alert')
  const up = ib(ArrowUp, t('Subir un nivel'), () => go(shown.parent ?? ''))
  const accept = button(action, () => finish(), 'primary', Check)
  const make = button(t('Nueva carpeta'), () => naming(!!creator.hidden), 'secondary', FolderPlus)
  const creator = el('form', 'browser-new', name, el('button', 'secondary', t('Crear')))
  creator.hidden = true
  const naming = (on: boolean) => {
    creator.hidden = !on
    name.value = ''
    ;(on ? name : query).focus()
  }
  const inside = (folder: string) =>
    shown.path ? shown.path.replace(/\\$/, '') + '\\' + folder : folder
  const highlight = () => {
    rows.forEach((r, i) => r.classList.toggle('highlight', i === selected))
    rows[selected]?.scrollIntoView({ block: 'nearest' })
  }
  function draw() {
    selected = 0
    const found = shown.folders.filter((f) => queryMatch(f, query.value))
    rows = found.map((f, i) => {
      const row = button(f, () => go(inside(f)), 'palette-row', shown.path ? Folder : HardDrive)
      row.onpointermove = () => {
        selected = i
        highlight()
      }
      return row
    })
    list.replaceChildren(...rows)
    if (!rows.length)
      list.append(
        el(
          'p',
          'muted',
          query.value.trim() ? t('Ninguna carpeta coincide.') : t('No hay carpetas dentro.'),
        ),
      )
    highlight()
  }
  // A slow location must not replace the one opened after it.
  async function go(to: string) {
    const mine = ++turn
    problem.textContent = ''
    try {
      const next = await waiting(
        invoke<Listing>('list_folders', { path: to }),
        (message) => mine === turn && (problem.textContent = message),
      )
      if (mine !== turn || !dialog.open) return false
      problem.textContent = ''
      shown = next
      path.value = next.path
      query.value = ''
      up.disabled = next.parent === null
      accept.disabled = make.disabled = !next.path
      creator.hidden = true
      draw()
      query.focus()
      return true
    } catch (e) {
      if (mine === turn && dialog.open) problem.textContent = tr(e)
      return false
    }
  }
  // What is written counts, also without pressing Enter in the field.
  async function finish() {
    if (folderKey(path.value.trim()) !== folderKey(shown.path) && !(await go(path.value))) return
    if (!shown.path || !dialog.open) return
    dialog.close()
    choose(shown.path)
  }
  const enter = (input: HTMLInputElement, run: () => unknown) => {
    input.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter' || e.isComposing) return
      e.preventDefault()
      run()
    })
  }
  enter(path, () => go(path.value))
  enter(query, () => rows[selected]?.click())
  query.oninput = draw
  query.addEventListener('keydown', (e) => {
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && rows.length) {
      e.preventDefault()
      selected = (selected + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length
      highlight()
    } else if (e.key === 'Backspace' && !query.value && shown.parent !== null) {
      e.preventDefault()
      void go(shown.parent)
    }
  })
  // One identifier for each name and place: a repeated request is served once.
  let id = ''
  let asked = ''
  creator.onsubmit = async (e) => {
    e.preventDefault()
    const parent = shown.path
    if (asked !== parent + '\n' + name.value) {
      asked = parent + '\n' + name.value
      id = crypto.randomUUID()
    }
    problem.textContent = ''
    try {
      const created = await waiting(
        invoke<string>('create_project', { id, parent, name: name.value }),
        (message) => shown.path === parent && (problem.textContent = message),
      )
      if (dialog.open && shown.path === parent) await go(created)
      else note(t('Se ha creado {0}', created))
    } catch (error) {
      if (dialog.open) problem.textContent = tr(error)
      else note(error)
    }
  }
  const places = projectPlaces('', start, recent, home).map((p) =>
    button(splitFolder(p).leaf, () => go(p), 'place', undefined, p),
  )
  body.append(
    el('div', 'browser-path', up, path),
    el('div', 'places', ...places),
    el('div', 'palette-field', icon(Search, 16), query),
    list,
    creator,
    problem,
    el(
      'div',
      'dialog-actions browser-actions',
      make,
      button(t('Cancelar'), () => dialog.close(), 'secondary'),
      accept,
    ),
  )
  dialog.addEventListener('close', closed, { once: true })
  dialog.showModal()
  query.focus()
  void go(start).then((ok) => ok || (dialog.open && go(home)))
}
