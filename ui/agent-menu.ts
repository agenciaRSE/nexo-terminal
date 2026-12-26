import { t } from './i18n.ts'
import { Bot, ClipboardPaste, Copy } from 'lucide'
import { el, icon, note } from './dom.ts'
import { menuStep } from './logic.ts'
import type { AgentCli } from './types.ts'

const STORE = 'nexo-last-agent'
type Actions = {
  /** The active session can start the agent. Otherwise it opens in a new tab. */
  here: boolean
  launch: (command: string, fresh: boolean) => void
  copy?: () => void
  paste?: () => void
  closed: () => void
}

/** The last agent used has the focus, so Enter starts it again. */
export function agentMenu(agents: AgentCli[], x: number, y: number, actions: Actions) {
  document.querySelector<HTMLElement>('.agent-menu')?.hidePopover()
  const menu = el('div', 'agent-menu')
  menu.popover = 'auto'
  menu.role = 'menu'
  menu.setAttribute('aria-label', t('Abrir un agente'))
  const items: { node: HTMLButtonElement; text: string; go: (fresh: boolean) => void }[] = []
  const add = (glyph: typeof Bot, label: string, detail: string, go: (fresh: boolean) => void) => {
    const node = el(
      'button',
      'palette-row',
      icon(glyph, 16),
      el('span', '', label),
      el('span', 'spacer'),
      detail && el('kbd', '', detail),
    )
    node.type = 'button'
    node.role = 'menuitem'
    node.tabIndex = -1
    const run = (fresh: boolean) => {
      menu.hidePopover()
      go(fresh)
    }
    node.onclick = (e) => run(e.ctrlKey)
    node.onpointermove = () => node.focus({ preventScroll: true })
    items.push({ node, text: label, go: run })
    return node
  }
  menu.append(
    el(
      'div',
      'menu-title',
      el('strong', '', t('Abrir agente')),
      el('span', '', actions.here ? t('en esta pestaña') : t('en una pestaña nueva')),
    ),
  )
  for (const { command, name } of agents)
    menu.append(
      add(Bot, name, command, (fresh) => {
        try {
          localStorage.setItem(STORE, command)
        } catch {
          /* only the initial selection is lost */
        }
        actions.launch(command, fresh)
      }),
    )
  if (!agents.length) menu.append(el('p', 'muted', t('No se encontró ningún agente instalado.')))
  if (actions.copy || actions.paste) menu.append(el('hr'))
  if (actions.copy) menu.append(add(Copy, t('Copiar'), 'Ctrl C', actions.copy))
  if (actions.paste) menu.append(add(ClipboardPaste, t('Pegar'), 'Ctrl V', actions.paste))
  if (agents.length && actions.here)
    menu.append(el('div', 'menu-hint', el('kbd', '', 'Ctrl ↵'), t('Pestaña nueva')))
  menu.onkeydown = (e) => {
    if (e.isComposing || e.altKey || e.metaKey) return
    const at = items.findIndex((i) => i.node === document.activeElement)
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault()
      if (!e.repeat) items[at]?.go(e.ctrlKey)
      return
    }
    if (e.key === 'Tab') {
      e.preventDefault()
      menu.hidePopover()
      return
    }
    if (e.ctrlKey) return
    const next = menuStep(
      e.key,
      at,
      items.map((i) => i.text),
    )
    if (next === null) return
    e.preventDefault()
    items[next]?.node.focus()
  }
  menu.addEventListener('toggle', (e) => {
    if ((e as ToggleEvent).newState !== 'closed') return
    menu.remove()
    actions.closed()
  })
  menu.oncontextmenu = (e) => e.preventDefault()
  document.body.append(menu)
  menu.showPopover()
  const box = menu.getBoundingClientRect()
  menu.style.left = Math.max(6, Math.min(x, innerWidth - box.width - 6)) + 'px'
  menu.style.top = Math.max(6, Math.min(y, innerHeight - box.height - 6)) + 'px'
  const last = agents.findIndex((a) => a.command === localStorage.getItem(STORE))
  if (items.length) items[Math.max(0, last)].node.focus()
  else note(t('Instala un agente y vuelve a abrir el menú.'))
}
