import { invoke } from '@tauri-apps/api/core'
import { FolderPlus } from 'lucide'
import { button, el, icon, modal, note } from './dom.ts'
import { folderKey, projectPlaces, splitFolder } from './logic.ts'

const STORE = 'nexo-project-place-1'

/** Asks for a name and a location, creates the folder and opens it. */
export function newProject(
  current: string,
  recent: string[],
  home: string,
  open: (path: string) => void,
  closed: () => void,
) {
  const { dialog, body } = modal('Nuevo proyecto', 'project-dialog')
  const places = projectPlaces(localStorage.getItem(STORE) ?? '', current, recent, home)
  const name = el('input')
  const place = el('input')
  for (const input of [name, place]) {
    input.spellcheck = false
    input.autocomplete = 'off'
    input.required = true
  }
  place.value = places[0]
  const options = places.map((path) =>
    button(
      splitFolder(path).leaf,
      () => {
        place.value = path
        mark()
        name.focus()
      },
      'place',
      undefined,
      path,
    ),
  )
  const mark = () =>
    options.forEach((b, i) =>
      b.setAttribute('aria-pressed', String(folderKey(places[i]) === folderKey(place.value.trim()))),
    )
  place.oninput = mark
  mark()
  const problem = el('p', 'project-problem')
  problem.setAttribute('role', 'alert')
  const submit = el('button', 'primary', icon(FolderPlus), 'Crear y abrir')
  const list = el('div', 'places', ...options)
  list.setAttribute('role', 'group')
  list.setAttribute('aria-label', 'Ubicaciones usadas')
  const form = el(
    'form',
    'fields',
    el('label', 'field', 'Nombre', name),
    el('div', 'fields places-field', el('label', 'field', 'Ubicación', place), list),
    problem,
    el(
      'div',
      'dialog-actions',
      button('Cancelar', () => dialog.close(), 'secondary'),
      submit,
    ),
  )
  // The same identifier while nothing changes: a repeated request is served once.
  const id = crypto.randomUUID()
  form.onsubmit = async (e) => {
    e.preventDefault()
    if (submit.disabled) return
    submit.disabled = true
    problem.textContent = ''
    const parent = place.value.trim()
    try {
      const path = await invoke<string>('create_project', { id, parent, name: name.value })
      localStorage.setItem(STORE, parent)
      // The location took long and the user went on with something else.
      if (!dialog.open) {
        note('Se ha creado ' + path)
        return
      }
      dialog.close()
      open(path)
    } catch (error) {
      if (dialog.open) problem.textContent = String(error)
      else note(error)
    } finally {
      submit.disabled = false
    }
  }
  body.append(form)
  dialog.addEventListener('close', closed, { once: true })
  dialog.showModal()
  name.focus()
}

/** Shown while the Windows dialog, which is another process, is open. */
export function pickerNotice(cancel: () => void) {
  const { dialog, body } = modal('Selector de carpetas', 'confirm')
  body.append(
    el('p', '', 'Elige la carpeta en la ventana de Windows. Si no responde, cancela aquí.'),
    el(
      'div',
      'dialog-actions',
      button('Cancelar', () => dialog.close(), 'secondary'),
    ),
  )
  dialog.addEventListener('close', cancel, { once: true })
  dialog.showModal()
  return () => dialog.close()
}
