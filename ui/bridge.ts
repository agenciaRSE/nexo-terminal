import { invoke } from '@tauri-apps/api/core'
import { button, el, modal, note, row, toggle } from './dom.ts'
import { bridgeOffer } from './logic.ts'
import type { State } from './state.ts'
import { type BridgeAgent, type Provider, providers } from './types.ts'

const hints: Partial<Record<Provider, string>> = {
  claude: 'Un mensaje directo reactiva la conversación aunque esté en espera.',
  codex: 'La primera vez, abre /hooks en Codex y acepta los de Puente para recibir los avisos.',
}
const inTurn = 'Ve los mensajes en su siguiente turno o al consultar el buzón.'

const list = () => invoke<BridgeAgent[]>('bridge_agents')
async function change(targets: Provider[], on: boolean) {
  const agents = await invoke<BridgeAgent[]>('set_bridge', { providers: targets, on })
  const failed = agents.filter((a) => a.problem && targets.includes(a.provider))
  if (failed.length) note(failed.map((a) => `${providers[a.provider]}: ${a.problem}`).join(' '))
  else
    note(
      on
        ? 'Conectado. Se aplica a las sesiones que abras desde ahora.'
        : 'Desconectado. Las sesiones abiertas lo conservan hasta que las cierres.',
    )
  return agents
}

export function bridgeGroup(state: State) {
  const box = el('div', 'group bridge')
  box.append(row('Puente', 'Buscando agentes…', el('span')))
  let busy = false
  async function update(work: Promise<BridgeAgent[]>) {
    if (busy) return
    busy = true
    box.setAttribute('aria-busy', 'true')
    // Rebuilding the rows would drop the focus of whoever uses the keyboard.
    const label = box.contains(document.activeElement)
      ? document.activeElement?.getAttribute('aria-label')
      : null
    try {
      draw(await work)
    } catch (e) {
      note(e)
      draw(await list().catch(() => []))
    } finally {
      busy = false
      box.removeAttribute('aria-busy')
    }
    if (label) box.querySelector<HTMLElement>(`[aria-label="${label}"]`)?.focus()
  }
  function set(targets: Provider[], on: boolean) {
    state.save({ bridgeAsked: true })
    void update(change(targets, on))
  }
  function draw(agents: BridgeAgent[]) {
    const ready = agents.filter((a) => a.link === 'on' || a.link === 'off')
    const on = ready.some((a) => a.link === 'on')
    const everyone = ready.map((a) => a.provider)
    const main = row(
      'Puente',
      'Tus agentes pueden enviarse mensajes y reservar archivos cuando trabajan en la misma carpeta. Todo queda en este equipo. Se añade a la configuración de cada agente, así que también funciona fuera de Nexo.',
      ready.length ? toggle('Puente', on, (v) => set(everyone, v)) : el('span'),
    )
    const rows = agents.map((a) => {
      const name = providers[a.provider]
      if (a.link === 'external')
        return row(
          name,
          'Conectado con tu propia instalación de Puente.',
          el('span', 'available', 'Activo'),
        )
      if (a.link === 'blocked')
        return row(name, a.problem ?? 'No se puede cambiar.', el('span', 'offline', 'Sin cambios'))
      return row(
        name,
        hints[a.provider] ?? inTurn,
        toggle('Puente en ' + name, a.link === 'on', (v) => set([a.provider], v)),
      )
    })
    if (!agents.length)
      rows.push(
        row(
          'Sin agentes',
          'Admite Claude Code, Codex, Antigravity, OpenCode y Kimi Code. Aparecerán aquí al instalarlos.',
          el('span'),
        ),
      )
    box.replaceChildren(main, ...rows)
  }
  void update(list())
  return box
}

/** Ask once before changing the settings of other programs. */
export async function offerBridge(state: State) {
  const found = bridgeOffer(await list().catch(() => []), state.prefs.bridgeAsked)
  if (!found.length || document.querySelector('dialog[open]')) return
  const chosen = new Set(found)
  const { dialog, body } = modal('Tus agentes pueden hablar entre ellos', 'confirm bridge-offer')
  const later = button('Ahora no', () => dialog.close(), 'secondary')
  const go = button(
    'Activar',
    async () => {
      go.disabled = later.disabled = true
      try {
        await change([...chosen], true)
      } finally {
        dialog.close()
      }
    },
    'primary',
  )
  go.autofocus = true
  body.append(
    el(
      'p',
      '',
      'Puente les permite enviarse mensajes y avisar de qué archivos está tocando cada uno cuando trabajan en la misma carpeta. Todo queda en este equipo.',
    ),
    el(
      'div',
      'bridge-agents',
      ...found.map((p) =>
        row(
          providers[p],
          p === 'codex' ? 'Te pedirá revisar los avisos una vez, en /hooks.' : '',
          toggle('Puente en ' + providers[p], true, (v) => {
            if (v) chosen.add(p)
            else chosen.delete(p)
            go.disabled = !chosen.size
          }),
        ),
      ),
    ),
    el(
      'p',
      'footnote',
      'Se añade a la configuración de cada agente, también para usarlo fuera de Nexo. Puedes cambiarlo en Ajustes.',
    ),
    el('div', 'dialog-actions', later, go),
  )
  dialog.addEventListener('close', () => state.save({ bridgeAsked: true }), { once: true })
  dialog.showModal()
}
