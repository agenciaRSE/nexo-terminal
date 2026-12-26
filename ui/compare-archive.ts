import { t } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { Clipboard, FolderOpen, RotateCcw, Terminal } from 'lucide'
import { comparisonId, type Brief } from './compare-logic.ts'
import { button, copy, el, ib, note } from './dom.ts'
import type { ResultCard } from './compare-card.ts'

/** Saves every result as soon as it ends, in a folder of its own. */
export class ComparisonArchive {
  root = el('div', 'compare-archive')
  id = ''
  private path = ''
  private brief?: Brief
  private created = 0
  private favorite: number | null = null
  private active = 0
  private cards: () => ResultCard[]
  private open: (path: string) => void

  constructor(cards: () => ResultCard[], open: (path: string) => void) {
    this.cards = cards
    this.open = open
  }
  get saving() {
    return this.active > 0
  }
  start(brief: Brief) {
    this.brief = brief
    this.created = Date.now()
    this.id = comparisonId(brief.prompt, new Date(this.created))
    this.path = ''
    this.favorite = null
  }
  resume(id: string, path: string, brief: Brief, created: number, favorite: number | null) {
    Object.assign(this, { id, path, brief, created, favorite })
  }
  private async task() {
    const { prompt, context, shell, output } = this.brief!
    const task = { prompt, context, shell, output, created: this.created, favorite: this.favorite }
    this.path = await invoke<string>('save_comparison', { id: this.id, task })
  }
  async mark(favorite: number | null) {
    this.favorite = favorite
    if (this.path) await this.task().catch(note)
  }
  async save(card: ResultCard) {
    const { id } = this
    this.active++
    this.draw()
    try {
      if (!this.path) await this.task()
      const version = card.result()
      const put = (files = version.files) =>
        invoke('save_version', { id, slot: card.slot, version: { ...version, files } })
      // Files recovered from a cut answer may have an unusable name. The text matters more.
      await put().catch((e) => {
        if (card.project || !version.files.length) throw e
        return put([])
      })
      card.stored = true
    } catch (e) {
      note(t('No se pudo guardar la versión {0}. {1}', card.letter, e))
    } finally {
      this.active--
      this.draw()
    }
  }
  draw() {
    const failed = this.cards().filter((c) => c.status && !c.stored)
    if (this.saving) this.root.replaceChildren(el('small', '', t('Guardando…')))
    else if (failed.length)
      this.root.replaceChildren(
        el('small', 'warn', t('Hay resultados sin guardar.')),
        button(
          t('Guardar de nuevo'),
          () => Promise.all(failed.map((c) => this.save(c))),
          'secondary',
          RotateCcw,
        ),
      )
    else if (this.path)
      this.root.replaceChildren(
        el('small', '', t('Guardado automáticamente en '), el('span', 'good', this.path)),
        ib(Clipboard, t('Copiar ruta de la comparación'), () => copy(this.path)),
        ib(FolderOpen, t('Abrir carpeta'), () => invoke('open_saved', { id: this.id })),
        ib(Terminal, t('Abrir en Terminal'), () => this.open(this.path)),
      )
    else this.root.replaceChildren()
  }
}
