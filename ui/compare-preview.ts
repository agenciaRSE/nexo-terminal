import { t } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { Globe, Monitor, RotateCw, Smartphone } from 'lucide'
import { button, el, ib, modal, note } from './dom.ts'
import type { ResultCard } from './compare-card.ts'
import type { ProjectFile } from './types.ts'

export type Device = 'desktop' | 'mobile'
export const devices = [
  ['desktop', t('Escritorio'), Monitor],
  ['mobile', t('Móvil'), Smartphone],
] as const

// Each load gets a new address, because the host only identifies the session.
let loads = 0

/** A page written by a model, isolated by src/preview.rs and scaled to fit. */
export class Stage {
  root = el('div', 'preview-stage')
  private frame = el('iframe')
  private slot: number
  private files: ProjectFile[]
  private page: string
  private size: Device

  constructor(slot: number, files: ProjectFile[], page: string, title: string, size: Device) {
    this.slot = slot
    this.files = files
    this.page = page
    this.size = size
    this.frame.title = title
    this.frame.setAttribute('sandbox', 'allow-scripts allow-forms')
    this.root.append(this.frame)
    new ResizeObserver(() => this.fit()).observe(this.root)
    void this.load()
  }
  async load() {
    try {
      await invoke('set_preview', { slot: this.slot, files: this.files })
      const path = this.page.split('/').map(encodeURIComponent).join('/')
      this.frame.src = `http://nexo-preview.${'abcdefgh'[this.slot]}.localhost/${path}?v=${++loads}`
    } catch (e) {
      note(e)
    }
  }
  resize(size: Device) {
    this.size = size
    this.fit()
  }
  private fit() {
    const { clientWidth: width, clientHeight: height } = this.root
    if (!width) return
    const natural = this.size === 'mobile' ? 390 : Math.max(1280, width)
    const scale = Math.min(1, width / natural)
    Object.assign(this.frame.style, {
      width: natural + 'px',
      height: height / scale + 'px',
      left: (width - natural * scale) / 2 + 'px',
      transform: `scale(${scale})`,
    })
  }
}

export function segmented<T extends string>(
  label: string,
  options: readonly (readonly [T, string, Parameters<typeof ib>[0]?])[],
  current: T,
  change: (value: T) => void,
) {
  const root = el('div', 'segmented')
  root.setAttribute('role', 'group')
  root.setAttribute('aria-label', label)
  for (const [value, text, glyph] of options) {
    const b = button(
      text,
      () => {
        for (const other of root.children) other.setAttribute('aria-pressed', String(other === b))
        change(value)
      },
      '',
      glyph,
    )
    b.setAttribute('aria-pressed', String(value === current))
    root.append(b)
  }
  return root
}

/** Shows one version at full size and switches between them in the same place. */
export function zoom(cards: ResultCard[], first: ResultCard, path: string, size: Device) {
  const shown = cards.filter((card) => card.pages.length)
  const { dialog, body } = modal(t('Vista previa'), 'compare-zoom')
  let card = first
  let stage: Stage
  const holder = el('div', 'zoom-stage')
  const name = el('span', 'ellipsis muted')
  const open = ib(Globe, t('Abrir en el navegador'), () => card.browse(path))
  const draw = () => {
    stage = card.stage(path, size)
    name.textContent = card.name
    open.disabled = !card.stored
    holder.replaceChildren(stage.root)
  }
  body.append(
    el(
      'div',
      'compare-view',
      shown.length > 1 &&
        segmented(
          t('Versión'),
          shown.map((c) => [c.letter, c.letter] as const),
          first.letter,
          (letter) => {
            card = shown.find((c) => c.letter === letter)!
            draw()
          },
        ),
      segmented(t('Pantalla'), devices, size, (value) => {
        size = value
        stage.resize(value)
      }),
      name,
      ib(RotateCw, t('Recargar'), () => stage.load()),
      open,
    ),
    holder,
  )
  dialog.showModal()
  draw()
  // The same host serves the thumbnail, which may have been showing another page.
  dialog.addEventListener('close', () => holder.replaceChildren())
}
