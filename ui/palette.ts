import { t } from './i18n.ts'
import {
  Bot,
  ArrowLeftToLine,
  ArrowRight,
  ArrowRightToLine,
  ChartNoAxesColumn,
  Columns2,
  GitCompareArrows,
  Command,
  Copy,
  ClipboardPaste,
  FolderClock,
  FolderOpen,
  FolderPlus,
  History,
  PanelLeft,
  Plus,
  Search,
  Settings2,
  Sparkles,
  Terminal,
  Trash2,
  Workflow,
  X,
} from 'lucide'
import { button, el, icon, keycap, modal } from './dom.ts'
import { queryMatch } from './logic.ts'

const actions: [string, string, string, typeof Command][] = [
  ['new', t('Nueva pestaña'), 'Ctrl ⇧ T', Plus],
  ['shell', t('Elegir intérprete y carpeta'), '', FolderOpen],
  ['launch', t('Abrir un agente'), t('Clic derecho'), Bot],
  ['folders', t('Ir a una carpeta reciente'), 'Ctrl ⇧ O', FolderClock],
  ['project', t('Nuevo proyecto'), '', FolderPlus],
  ['split', t('Dividir el panel'), 'Ctrl ⇧ D', Columns2],
  ['move-left', t('Mover la pestaña a la izquierda'), t('Ctrl ⇧ RePág'), ArrowLeftToLine],
  ['move-right', t('Mover la pestaña a la derecha'), t('Ctrl ⇧ AvPág'), ArrowRightToLine],
  ['close-tab', t('Cerrar la pestaña'), 'Ctrl W', X],
  ['sidebar', t('Pestañas en la barra lateral o arriba'), 'Ctrl ⇧ B', PanelLeft],
  ['find', t('Buscar en la sesión'), 'Ctrl ⇧ F', Search],
  ['history', t('Ver bloques de comandos'), 'Ctrl ⇧ H', History],
  ['assistant', t('Mostrar u ocultar el asistente'), 'Ctrl ⇧ A', Sparkles],
  ['copy', t('Copiar selección de la terminal'), 'Ctrl C', Copy],
  ['paste', t('Pegar en la terminal'), 'Ctrl V', ClipboardPaste],
  ['clear', t('Limpiar la consola'), 'Ctrl ⇧ L', Trash2],
  ['terminal', t('Ir a Terminal'), '', Terminal],
  ['agents', t('Abrir Agentes'), '', Workflow],
  ['compare', t('Comparar agentes y modelos'), '', GitCompareArrows],
  ['analytics', t('Consultar Analíticas'), '', ChartNoAxesColumn],
  ['settings', t('Abrir Ajustes'), 'Ctrl ,', Settings2],
]
export function palette(run: (cmd: string) => void) {
  const { dialog, body } = modal(t('Acciones'), 'palette')
  const query = el('input')
  query.setAttribute('aria-label', t('Buscar acciones'))
  query.placeholder = t('Buscar una acción…')
  query.spellcheck = false
  const list = el('div', 'results')
  let current = 0
  let buttons: HTMLButtonElement[] = []
  function highlight() {
    buttons.forEach((b, i) => b.classList.toggle('highlight', i === current))
    buttons[current]?.scrollIntoView({ block: 'nearest' })
  }
  function draw() {
    current = 0
    buttons = actions
      .filter(([, label]) => queryMatch(label, query.value))
      .map(([cmd, label, keys, glyph], i) => {
        const b = button(
          label,
          () => {
            dialog.close()
            run(cmd)
          },
          'palette-row',
          glyph,
        )
        b.append(el('span', 'spacer'), keys ? keycap(keys) : icon(ArrowRight, 14))
        b.onpointermove = () => {
          current = i
          highlight()
        }
        return b
      })
    list.replaceChildren(...buttons)
    highlight()
    if (!buttons.length) list.append(el('p', 'muted', t('Ninguna acción coincide con la búsqueda.')))
  }
  query.oninput = draw
  query.onkeydown = (e) => {
    if (e.key === 'Enter') {
      e.preventDefault()
      buttons[current]?.click()
    }
    if (['ArrowDown', 'ArrowUp'].includes(e.key) && buttons.length) {
      e.preventDefault()
      current = (current + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length
      highlight()
    }
  }
  body.append(el('div', 'palette-field', icon(Command, 18), query), list)
  dialog.showModal()
  draw()
  query.focus()
}
