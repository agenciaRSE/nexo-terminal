import { locale, t } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { ChevronDown, FolderOpen, Trash2 } from 'lucide'
import { button, confirmDialog, el, ib, note } from './dom.ts'
import { modelName } from './meta.ts'

type Entry = { id: string; title: string; created: number; versions: string[] }
const date = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' })

/** Comparisons saved on this computer, the most recent first. */
export class CompareHistory {
  root = el('section', 'compare-history')
  private limit = 5
  private open: (id: string) => Promise<void>
  private current: () => string

  constructor(open: (id: string) => Promise<void>, current: () => string) {
    this.open = open
    this.current = current
  }
  async refresh() {
    let entries: Entry[] = []
    try {
      entries = await invoke<Entry[]>('list_comparisons')
    } catch (e) {
      note(e)
    }
    this.root.hidden = !entries.length
    const list = el('div', 'group')
    for (const { id, title, created, versions } of entries.slice(0, this.limit)) {
      const models = versions.map((v) => modelName(v)).join(', ')
      const item = button('', () => this.open(id), 'history-open')
      item.append(
        el('strong', 'ellipsis', title.split('\n')[0]),
        el('small', 'ellipsis', date.format(created) + (models && ' · ' + models)),
      )
      item.title = t('Abrir comparación')
      const remove = ib(Trash2, t('Borrar comparación'), () => this.remove(id, title))
      remove.disabled = id === this.current()
      list.append(
        el(
          'div',
          'history-row',
          item,
          ib(FolderOpen, t('Abrir carpeta'), () => invoke('open_saved', { id })),
          remove,
        ),
      )
    }
    this.root.replaceChildren(el('h2', '', t('Comparaciones guardadas')), list)
    if (entries.length > this.limit)
      this.root.append(
        button(
          t('Ver más'),
          () => {
            this.limit += 20
            return this.refresh()
          },
          'mini',
          ChevronDown,
        ),
      )
  }
  private async remove(id: string, title: string) {
    if (
      !(await confirmDialog(
        t('Borrar comparación'),
        t(
          'Se borrará su carpeta con todas las versiones, incluidos los archivos que hayas añadido. Esta acción es irreversible.',
        ),
        t('Borrar'),
        title,
        true,
      ))
    )
      return
    await invoke('delete_comparison', { id })
    await this.refresh()
  }
}
