import { t } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { CornerDownLeft, Folder, FolderOpen, FolderPlus, History, Plus, X } from 'lucide'
import { button, el, ib, icon, keycap, modal, note } from './dom.ts'
import { addFolder, folderKey, queryMatch, readFolders, splitFolder } from './logic.ts'

const STORE = 'nexo-folders-1'

/** The last folders used in any session, the most recent first. */
export class Folders {
  private home: string
  constructor(home: string) {
    this.home = home
  }
  // Read every time. A second window shares the same list.
  get list() {
    return readFolders(localStorage.getItem(STORE))
  }
  private save(list: string[]) {
    try {
      localStorage.setItem(STORE, JSON.stringify(list))
    } catch {
      note(t('No se pudieron guardar las carpetas recientes.'))
    }
  }
  // Sessions start in the home folder, so it would always be there.
  visit(path: string, restored = false) {
    if (folderKey(path) !== folderKey(this.home)) this.save(addFolder(this.list, path, restored))
  }
  forget(path: string) {
    this.save(this.list.filter((f) => folderKey(f) !== folderKey(path)))
  }

  /** `here` tells whether the active tab can change its folder. */
  show(
    current: string,
    here: boolean,
    open: (path: string, fresh: boolean) => void,
    pick: () => void,
    create: () => void,
  ) {
    const { dialog, body } = modal(t('Carpetas recientes'), 'palette folders')
    const query = el('input')
    query.setAttribute('aria-label', t('Buscar en las carpetas recientes'))
    query.placeholder = t('Buscar una carpeta reciente…')
    query.spellcheck = false
    const list = el('div', 'results')
    const problem = el('p', 'folder-problem')
    problem.setAttribute('role', 'alert')
    problem.hidden = true
    let selected = 0
    let rows: { root: HTMLElement; go: (fresh: boolean) => unknown }[] = []
    let checking = false
    const highlight = () => {
      rows.forEach((r, i) => r.root.classList.toggle('highlight', i === selected))
      rows[selected]?.root.scrollIntoView({ block: 'nearest' })
    }
    const choose = async (path: string, fresh: boolean) => {
      if (checking) return
      checking = true
      try {
        const found = await invoke<boolean>('folder_exists', { path })
        if (!dialog.open) return
        if (found) {
          dialog.close()
          open(path, fresh)
          return
        }
        // It may be on a drive that is not connected now, so it stays listed.
        problem.textContent = t('No se encuentra {0}', path)
        problem.hidden = false
      } finally {
        checking = false
      }
    }
    const track = (root: HTMLElement, go: (fresh: boolean) => unknown) => {
      const index = rows.push({ root, go }) - 1
      root.onpointermove = () => {
        if (selected === index) return
        selected = index
        highlight()
      }
      return root
    }
    const draw = (restart = false) => {
      rows = []
      problem.hidden = true
      const found = this.list.filter(
        (f) => folderKey(f) !== folderKey(current) && queryMatch(f, query.value),
      )
      const other = () => {
        dialog.close()
        pick()
      }
      const project = () => {
        dialog.close()
        create()
      }
      const fresh = button(t('Nuevo proyecto…'), project, 'palette-row folder-browse', FolderPlus)
      const browse = button(t('Elegir otra carpeta…'), other, 'palette-row folder-browse', FolderOpen)
      // Above the list, which can be long.
      const actions = [track(fresh, project), track(browse, other)]
      if (restart) selected = found.length ? actions.length : 0
      const items: Node[] = found.map((path) => {
        const { parent, leaf } = splitFolder(path)
        const main = button('', () => choose(path, false), 'folder-main', Folder, path)
        main.append(el('span', 'folder-leaf', leaf), el('span', 'folder-parent ellipsis', parent))
        const row = el(
          'div',
          'palette-row folder-row',
          main,
          here && ib(Plus, t('Abrir {0} en una pestaña nueva', leaf), () => choose(path, true)),
          ib(X, t('Quitar {0} de la lista', leaf), () => {
            this.forget(path)
            draw()
            query.focus()
          }),
        )
        return track(row, (fresh) => choose(path, fresh))
      })
      if (!items.length)
        items.push(
          el(
            'p',
            'muted',
            query.value.trim()
              ? t('Ninguna carpeta reciente coincide con la búsqueda.')
              : t('No hay más carpetas recientes.'),
          ),
        )
      list.replaceChildren(...actions, ...items)
      selected = Math.min(selected, rows.length - 1)
      highlight()
    }
    query.oninput = () => draw(true)
    query.onkeydown = (e) => {
      if (e.isComposing) return
      if (e.key === 'Enter') {
        e.preventDefault()
        const result = rows[selected]?.go(e.ctrlKey)
        if (result instanceof Promise) result.catch(note)
      }
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault()
        selected = (selected + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length
        highlight()
      }
    }
    const hint = here
      ? [
          el('span', '', icon(CornerDownLeft, 13), t('Cambiar en esta pestaña')),
          el('span', '', keycap('Ctrl ↵'), t('Pestaña nueva')),
        ]
      : [el('span', '', icon(CornerDownLeft, 13), t('Abrir en una pestaña nueva'))]
    body.append(
      el('div', 'palette-field', icon(History, 18), query),
      list,
      problem,
      el('div', 'folder-hint', ...hint),
    )
    dialog.showModal()
    draw(true)
    query.focus()
    return dialog
  }
}
