import { invoke } from '@tauri-apps/api/core'
import { Clipboard, Download, Terminal } from 'lucide'
import { button, confirmDialog, copy, el, ib, note } from './dom.ts'
import type { ResultCard } from './compare-card.ts'

export class ComparisonArchive {
  root = el('div', 'compare-archive')
  saved = false
  saving = false
  private cards: () => ResultCard[]
  private open: (path: string) => void

  constructor(cards: () => ResultCard[], open: (path: string) => void) {
    this.cards = cards
    this.open = open
  }

  reset() {
    this.saved = false
    this.root.replaceChildren(
      el('small', '', 'Guarda los resultados y las métricas en una carpeta nueva en Descargas.'),
      button('Guardar comparación', () => this.export(), 'primary', Download),
    )
  }
  private async export() {
    if (this.saving || this.cards().some((c) => !c.status)) return
    this.saving = true
    try {
      const sessions = this.cards().map((c) => c.result())
      const projects = sessions.filter((s) => s.files.length)
      const details = projects.length
        ? 'Cada proyecto válido tendrá su propia carpeta. Revisa los archivos antes de ejecutarlos.'
        : 'El informe incluirá las respuestas y el texto parcial recibido.'
      if (
        !(await confirmDialog(
          'Guardar comparación',
          'Se guardará un informe de las sesiones, con sus resultados y métricas. ' +
            details +
            ' Nexo no añadirá la tarea ni el adjunto al informe. Los modelos pueden citarlos en sus respuestas.',
          'Guardar',
          sessions.map((s, i) => 'ABCD'[i] + ' · ' + s.report.split('\n')[0]).join('\n'),
        ))
      )
        return
      const path = await invoke<string>('save_results', { results: { kind: 'comparison', sessions } })
      this.saved = true
      this.root.replaceChildren(
        el('small', 'good', path),
        ib(Clipboard, 'Copiar ruta de la comparación', () => copy(path)),
        button('Abrir en Terminal', () => this.open(path), 'secondary', Terminal),
      )
      note('Comparación guardada en Descargas.')
    } finally {
      this.saving = false
    }
  }
}
