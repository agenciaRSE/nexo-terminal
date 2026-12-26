import { language, t, tr } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import {
  ChartNoAxesColumn,
  GitCompareArrows,
  Command,
  Minus,
  RefreshCw,
  Settings2,
  Square,
  SquareTerminal,
  Workflow,
  X,
  TriangleAlert,
} from 'lucide'
import { $, button, confirmDialog, el, empty, ib, icon, keycap, note } from './dom.ts'
import type { Activity, Boot, Conversation, Ended, Page, TerminalClient } from './types.ts'
import { State } from './state.ts'
import { Workspace } from './workspace.ts'
import { Assistant } from './assistant.ts'
import { Compare } from './compare.ts'
import { Analytics } from './analytics.ts'
import { team } from './team.ts'
import { settings } from './settings.ts'
import { palette } from './palette.ts'
import { keepTyping } from './focus.ts'
import { shortcut } from './logic.ts'
import { offerBridge } from './bridge.ts'
import { watchFaults } from './faults.ts'
import { watchOrders } from './orders.ts'
import { watchUpdates } from './updates.ts'

watchFaults()

async function start() {
  document.documentElement.lang = language
  $('nav').setAttribute('aria-label', t('Secciones'))
  $('#terminal h1').textContent = t('Terminal de Nexo')
  $('#tabs').setAttribute('aria-label', t('Sesiones'))
  $('#veil').setAttribute('aria-label', t('Cerrar asistente'))
  $('#assistant').setAttribute('aria-label', t('Asistente'))
  $('#agents').setAttribute('aria-label', t('Agentes'))
  $('#compare').setAttribute('aria-label', t('Comparar'))
  $('#analytics').setAttribute('aria-label', t('Analíticas'))
  $('#settings').setAttribute('aria-label', t('Ajustes'))
  const win = getCurrentWindow()
  if (language === 'en') await invoke('use_english')
  const boot = await invoke<Boot>('bootstrap')
  const state = new State(boot)
  const nav = $('nav')
  const pages: [Page, string, typeof Square][] = [
    ['terminal', 'Terminal', SquareTerminal],
    ['agents', t('Agentes'), Workflow],
    ['compare', t('Comparar'), GitCompareArrows],
    ['analytics', t('Analíticas'), ChartNoAxesColumn],
  ]
  for (const [id, title, glyph] of pages) {
    const b = button(title, () => state.show(id), 'nav-link', glyph)
    b.dataset.page = id
    b.setAttribute('aria-label', title)
    b.title = title
    nav.append(b)
  }
  const tool = ib(Command, t('Paleta de acciones · Ctrl + K'), () => run('palette'), 'tool-command')
  tool.append(keycap('Ctrl K'))
  const gear = ib(Settings2, t('Ajustes · Ctrl + ,'), () => state.show('settings'))
  gear.dataset.page = 'settings'
  $('#tools').append(tool, gear)
  $('#window').append(
    ib(Minus, t('Minimizar'), () => win.minimize()),
    ib(Square, t('Maximizar o restaurar'), () => win.toggleMaximize()),
    ib(X, t('Cerrar Nexo'), () => closeApp(), 'close-app'),
  )
  const workspace = new Workspace(state, {
    run,
    attach: (text, diagnose) => assistant.editAttachment(text, diagnose),
    changed: () => assistant.changed(),
  })
  const assistant = new Assistant(state, workspace)
  const compare = new Compare(state, workspace)
  const analytics = new Analytics(state, () => {
    state.show('terminal')
    assistant.show()
  })
  type Sessions = {
    titles: Record<number, string>
    clients: Record<number, TerminalClient>
    activity: Record<number, Activity>
    sessions: Record<number, Conversation | null>
    ended: Ended[]
    failed: boolean
  }
  await listen<Sessions>('terminal-usage', ({ payload }) => {
    workspace.updateSessions(
      payload.titles,
      payload.clients,
      payload.activity,
      payload.ended,
      payload.sessions,
    )
    if (payload.failed) note(t('No se pudo registrar la actividad de la terminal.'))
    state.dispatchEvent(new Event('usage'))
  })
  await listen<number>('focus-pane', ({ payload }) => workspace.reveal(payload))
  let confirming = false
  async function closeApp(next = '') {
    if (confirming) return
    confirming = true
    try {
      const needsConfirm =
        (workspace.liveCount > 0 && state.prefs.confirmClose) || assistant.busy || compare.needsConfirm
      if (
        (needsConfirm || next) &&
        !(await confirmDialog(
          next ? t('Reiniciar Nexo con la {0}', next) : t('Cerrar Nexo'),
          t(
            'Se cerrarán las sesiones de terminal y se detendrán las tareas activas. Se perderán los bloques, las conversaciones del Asistente y los resultados que no hayas guardado.{0}',
            state.prefs.restore
              ? t(
                  ' Al volver a abrir Nexo se recuperarán las pestañas y las conversaciones de Claude Code, Codex y Antigravity.',
                )
              : '',
          ),
          next ? t('Reiniciar') : t('Cerrar Nexo'),
          undefined,
          true,
        ))
      )
        return
      // A full disk must not keep the window open.
      await workspace.saveNow().catch(console.error)
      // The new version waits until this one has closed.
      if (next) await invoke('open_new_version')
      await win.destroy()
    } finally {
      confirming = false
    }
  }
  await win.onCloseRequested((e) => {
    e.preventDefault()
    void closeApp()
  })
  function run(cmd: string) {
    if (cmd === 'palette') {
      palette(run)
      return
    }
    if (['terminal', 'agents', 'compare', 'analytics', 'settings'].includes(cmd)) {
      state.show(cmd as Page)
      return
    }
    if (cmd === 'assistant') {
      const wasOpen = state.page === 'terminal' && assistant.open
      state.show('terminal')
      assistant.show(!wasOpen)
      return
    }
    // Cancelling the list of folders or a new project keeps the current view.
    if (state.page !== 'terminal' && !['folders', 'project'].includes(cmd)) state.show('terminal')
    workspace.execute(cmd)
  }
  function status() {
    const active = state.data.models.filter((m) => !m.unavailable)
    const n = new Set(active.map((m) => m.provider)).size
    const models = button(
      state.refreshing
        ? t('Buscando modelos…')
        : `${active.length} ${active.length === 1 ? t('modelo') : t('modelos')} · ${n} ${n === 1 ? t('proveedor') : t('proveedores')}`,
      () => state.show('settings'),
      'model-count',
      Workflow,
    )
    models.title = t('Modelos detectados. La disponibilidad depende de cada cuenta.')
    const status = $('#app-info')
    status.replaceChildren()
    if (!state.data.persistent)
      status.append(el('span', 'warn', icon(TriangleAlert, 14), t('Métricas temporales')))
    if (installed) {
      const restart = button(
        t('{0} lista · Reiniciar', installed),
        () => closeApp(installed),
        'new-version',
        RefreshCw,
        t('Tienes abierta la {0}. Reinicia Nexo para usar la {1}.', state.data.version, installed),
      )
      restart.setAttribute('aria-label', t('Reiniciar Nexo con la versión {0}', installed))
      status.append(restart)
    }
    status.append(models)
  }
  // A new build replaces the executable while this window is open.
  let installed = ''
  async function checkVersion() {
    const found = (await invoke<string | null>('pending_version').catch(() => null)) ?? ''
    if (found === installed) return
    installed = found
    status()
  }
  state.addEventListener('version', () => void checkVersion())
  state.addEventListener('detecting', status)
  state.addEventListener('models', () => {
    status()
    if (state.page === 'settings') settings(state)
    if (state.page === 'agents' && !$('#agents').contains(document.activeElement))
      team(state, (a, t) => assistant.fill(t, a))
  })
  state.addEventListener('page', () => {
    document.querySelectorAll<HTMLElement>('[data-page]').forEach((b) => {
      if (b.dataset.page === state.page) b.setAttribute('aria-current', 'page')
      else b.removeAttribute('aria-current')
    })
    for (const node of document.querySelectorAll<HTMLElement>('main>section'))
      node.hidden = node.id !== state.page
    const section = $('#' + state.page)
    if (state.page !== 'terminal') section.scrollTop = 0
    if (state.page === 'agents') team(state, (a, t) => assistant.fill(t, a))
    else if (state.page === 'compare') compare.show()
    else if (state.page === 'analytics') void analytics.show()
    else if (state.page === 'settings') settings(state)
    else workspace.focus()
  })
  document.addEventListener(
    'keydown',
    (e) => {
      if (
        e.defaultPrevented ||
        e.isComposing ||
        e.keyCode === 229 ||
        e.metaKey ||
        document.querySelector('dialog[open]')
      )
        return
      const inConsole = e.target instanceof Element && Boolean(e.target.closest('.xterm'))
      const cmd = shortcut(e, inConsole && workspace.active?.term.hasSelection())
      // Keep native clipboard shortcuts in forms and selectable answers.
      if ((cmd === 'copy' || cmd === 'paste') && !inConsole) return
      // Keep WebView2's native paste gesture. Block xterm's key handler,
      // but leave the browser default enabled so Pane can review the paste
      // event without requesting permission to read the clipboard.
      if (cmd === 'paste' && (!e.shiftKey || e.key === 'Insert')) {
        e.stopImmediatePropagation()
        return
      }
      const inForm =
        e.target instanceof HTMLElement &&
        e.target.matches('input,textarea,select') &&
        !e.target.closest('.xterm')
      if (!cmd || (inForm && !['palette', 'settings', 'assistant', 'folders'].includes(cmd))) return
      if (
        state.page !== 'terminal' &&
        !['palette', 'settings', 'assistant', 'new', 'folders'].includes(cmd)
      )
        return
      e.preventDefault()
      e.stopImmediatePropagation()
      if (!e.repeat || cmd === 'bigger' || cmd === 'smaller') run(cmd)
    },
    true,
  )
  keepTyping(
    () => state.page === 'terminal',
    () => workspace.focus(),
  )
  document.addEventListener('contextmenu', (e) => {
    if (!(e.target instanceof Element && e.target.closest('input,textarea,.answer,.prose,pre')))
      e.preventDefault()
  })
  status()
  state.show('terminal')
  void state.refresh()
  void checkVersion()
  window.setInterval(() => void checkVersion(), 60_000)
  watchUpdates(state)
  await Promise.all([document.fonts.load('14px "JetBrains Mono"'), document.fonts.ready])
  await workspace.restore()
  await watchOrders(
    () => workspace.room,
    (order) => workspace.order(order),
  )
  await offerBridge(state)
}

start().catch((e) => {
  $('main').replaceChildren(
    empty(
      t('No se pudo iniciar Nexo'),
      tr(e),
      TriangleAlert,
      button(t('Reintentar'), () => location.reload(), 'primary'),
    ),
  )
  note(t('Abre Nexo desde la aplicación de escritorio.'))
})
