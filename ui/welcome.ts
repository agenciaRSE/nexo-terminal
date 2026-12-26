import { t } from './i18n.ts'
import { Command, Columns2, Sparkles, X } from 'lucide'
import { button, el, ib, keycap } from './dom.ts'

// The mesh is a static vector. Its path is calculated once, with no animation loop in idle tabs.
function mesh() {
  const ns = 'http://www.w3.org/2000/svg'
  const drawing = document.createElementNS(ns, 'svg')
  drawing.setAttribute('viewBox', '0 0 640 192')
  drawing.setAttribute('preserveAspectRatio', 'none')
  drawing.setAttribute('aria-hidden', 'true')
  drawing.classList.add('mesh')
  for (let i = 0; i < 34; i++) {
    const t = i / 33
    const path = document.createElementNS(ns, 'path')
    path.setAttribute(
      'd',
      `M-10 ${114 + 34 * t} C 130 ${160 - 186 * t} 163 ${6 + 142 * t} 275 ${74 + 42 * t} S 430 ${182 - 215 * t} 503 ${87 - 37 * t} S 606 ${-20 + 228 * t} 666 ${58 + 91 * t}`,
    )
    path.setAttribute('fill', 'none')
    path.setAttribute('stroke', `rgb(${113 + 55 * t} ${222 + 11 * t} ${174 + 57 * t})`)
    path.setAttribute('stroke-width', '.95')
    path.setAttribute('opacity', String(0.26 + 0.36 * Math.sin(t * Math.PI)))
    drawing.append(path)
  }
  return drawing
}
export function welcome(version: string, shell: string, arch: string, action: (id: string) => void) {
  const item = (text: string, shortcut: string, glyph: typeof X, id: string) => {
    const b = button(text, () => action(id), 'hint', glyph)
    b.append(keycap(shortcut))
    return b
  }
  const header = el('div', 'welcome-name', el('strong', '', 'Nexo'), el('span', '', `v${version}`))
  const detail = el(
    'div',
    'welcome-machine',
    el('span', 'live-dot'),
    shell,
    el('i', 'middle-dot'),
    `Windows ${arch === 'aarch64' ? 'ARM64' : 'x64'}`,
  )
  const shortcuts = el(
    'div',
    'welcome-actions',
    item(t('Acciones'), 'Ctrl K', Command, 'palette'),
    item(t('Dividir'), 'Ctrl ⇧ D', Columns2, 'split'),
    item(t('Asistente'), 'Ctrl ⇧ A', Sparkles, 'assistant'),
  )
  const area: HTMLDivElement = el(
    'div',
    'welcome',
    mesh(),
    header,
    detail,
    shortcuts,
    ib(X, t('Ocultar bienvenida'), () => area.remove(), 'dismiss'),
  )
  return area
}
