import { t, tr } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { FolderPlus } from 'lucide'
import { button, el, icon, modal, note, waiting } from './dom.ts'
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
  const { dialog, body } = modal(t('Nuevo proyecto'), 'project-dialog')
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
  const submit = el('button', 'primary', icon(FolderPlus), t('Crear y abrir'))
  const list = el('div', 'places', ...options)
  list.setAttribute('role', 'group')
  list.setAttribute('aria-label', t('Ubicaciones usadas'))
  const form = el(
    'form',
    'fields',
    el('label', 'field', t('Nombre'), name),
    el('div', 'fields places-field', el('label', 'field', t('Ubicación'), place), list),
    problem,
    el(
      'div',
      'dialog-actions',
      button(t('Cancelar'), () => dialog.close(), 'secondary'),
      submit,
    ),
  )
  let turn = 0
  form.onsubmit = async (e) => {
    e.preventDefault()
    if (submit.disabled) return
    submit.disabled = true
    const mine = ++turn
    // Tauri can repeat a request. The identifier makes it be served once.
    const id = crypto.randomUUID()
    problem.textContent = ''
    const parent = place.value.trim()
    try {
      const path = await waiting(
        invoke<string>('create_project', { id, parent, name: name.value }),
        (message, failed) => {
          if (mine !== turn) return
          problem.textContent = message
          // Another location can be tried while this one does not answer.
          if (failed) submit.disabled = false
        },
      )
      localStorage.setItem(STORE, parent)
      // The location took long and the user went on with something else.
      if (!dialog.open || mine !== turn) {
        note(t('Se ha creado {0}', path))
        return
      }
      dialog.close()
      open(path)
    } catch (error) {
      if (dialog.open && mine === turn) problem.textContent = tr(error)
      else note(error)
    } finally {
      if (mine === turn) submit.disabled = false
    }
  }
  body.append(form)
  dialog.addEventListener('close', closed, { once: true })
  dialog.showModal()
  name.focus()
}
