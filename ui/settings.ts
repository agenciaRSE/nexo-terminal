import { invoke } from '@tauri-apps/api/core'
import { Database, RefreshCw, ShieldCheck, Trash2 } from 'lucide'
import { bridgeGroup } from './bridge.ts'
import { $, button, confirmDialog, el, heading, icon, note, row, select, toggle } from './dom.ts'
import { modelName, providers, tiers } from './meta.ts'
import type { State } from './state.ts'
import type { Provider, Settings } from './types.ts'
import { findUpdate } from './updates.ts'

export function settings(state: State) {
  const prefs = state.prefs
  const root = el('div', 'page-body')
  const refresh = button(
    'Detectar de nuevo',
    async () => {
      refresh.disabled = true
      if (await state.refresh()) note('Se ha actualizado el catálogo de modelos.')
    },
    'secondary',
    RefreshCw,
  )
  refresh.disabled = state.refreshing
  const keys = Object.keys(providers) as Provider[]
  const kind = select(
    'Proveedor permitido',
    [['', 'Automático'], ...keys.map((p) => [p, 'Solo ' + providers[p]] as const)],
    prefs.provider ?? '',
    (v) => state.save({ provider: v ? (v as Provider) : null }),
  )
  const providerList = el(
    'div',
    'group',
    row(
      'Proveedor permitido',
      'El proveedor elegido se aplica al asistente, a la segunda opinión y a todas las sesiones de Comparar.',
      kind,
    ),
  )
  const help: Record<Provider, string> = {
    codex:
      'Usa la sesión de la aplicación de Codex o de su CLI. Se leen los modelos visibles del catálogo local.',
    claude: 'Usa la sesión de Claude Code. La disponibilidad de cada familia depende de tu cuenta.',
    antigravity: 'Consulta los modelos y niveles de esfuerzo que muestra la CLI de Antigravity (agy).',
    opencode: 'Consulta el catálogo de OpenCode. Si hay dos versiones, se usa opencode2.',
    kimi: 'Usa los modelos configurados en Kimi Code, incluida la instalación de kimi2.',
    deepseek: 'Usa el modelo predeterminado del perfil de DeepSeek Harness para tareas de texto.',
    warp: 'Lee el catálogo de Warp con Oz. Usa un perfil exclusivo sin acceso a archivos, comandos ni MCP.',
    local:
      'Busca archivos GGUF y servidores de chat en este equipo, como llama.cpp y LM Studio. Solo carga los archivos al enviar la tarea.',
    ollama: 'Detecta modelos instalados en el servidor local de Ollama, en el puerto 11434.',
  }
  for (const key of keys) {
    const models = state.data.models.filter((m) => m.provider === key)
    const count = models.filter((m) => !m.unavailable).length
    const pending = models.find((m) => m.unavailable)?.unavailable
    const details = el('details', 'provider')
    const availability = el(
      'span',
      count ? 'available' : 'offline',
      el('i', 'live-dot'),
      count
        ? `${count} ${count === 1 ? 'modelo' : 'modelos'}`
        : pending
          ? 'Configurar'
          : state.refreshing
            ? 'Buscando…'
            : 'Sin detectar',
    )
    details.append(
      el('summary', '', el('strong', '', providers[key]), availability),
      el('p', '', help[key]),
    )
    if (pending) details.append(el('p', 'warn', pending))
    if (models.length && !(pending && models.length === 1 && models[0].id === 'default')) {
      const list = el('div', 'catalog')
      for (const m of models)
        list.append(
          el(
            'div',
            '',
            el('span', 'mono', m.label ?? modelName(m.id)),
            el('small', '', m.unavailable ? 'Pendiente' : tiers[m.tier]),
          ),
        )
      details.append(list)
    }
    providerList.append(details)
  }
  const startup = el('input')
  startup.placeholder = state.data.home
  startup.value = prefs.startupFolder
  startup.autocomplete = 'off'
  startup.spellcheck = false
  startup.setAttribute('aria-label', 'Carpeta inicial')
  startup.onchange = () => state.save({ startupFolder: startup.value.trim() })
  const shell = select(
    'Intérprete predeterminado',
    state.data.shells.map((s) => [s.id, s.name]),
    prefs.shell,
    (s) => state.save({ shell: s }),
  )
  const font = select(
    'Tamaño de letra',
    Array.from({ length: 14 }, (_, i) => [String(i + 11), i + 11 + ' px']),
    String(prefs.fontSize),
    (s) => state.save({ fontSize: Number(s) }),
  )
  const renderer = select<Settings['renderer']>(
    'Renderizado',
    [
      ['auto', 'WebGL automático'],
      ['dom', 'DOM'],
    ],
    prefs.renderer,
    (v) => state.save({ renderer: v }),
  )
  const lines = select(
    'Líneas de historial',
    [
      ['1000', '1.000'],
      ['5000', '5.000'],
      ['10000', '10.000'],
      ['20000', '20.000'],
      ['50000', '50.000'],
    ],
    String(prefs.scrollback),
    (v) => state.save({ scrollback: Number(v) }),
  )
  const cursor = select<Settings['cursor']>(
    'Cursor',
    [
      ['block', 'Bloque'],
      ['bar', 'Barra'],
      ['underline', 'Subrayado'],
    ],
    prefs.cursor,
    (v) => state.save({ cursor: v }),
  )
  const tabs = select<Settings['tabs']>(
    'Posición de las pestañas',
    [
      ['top', 'Arriba'],
      ['side', 'Barra lateral'],
    ],
    prefs.tabs,
    (v) => state.save({ tabs: v }),
  )
  const orders = select<Settings['orderMode']>(
    'Permisos de Claude Code en los encargos',
    [
      ['manual', 'Manual'],
      ['auto', 'Automático'],
    ],
    prefs.orderMode,
    (v) => state.save({ orderMode: v }),
  )
  const terminal = el(
    'div',
    'group',
    row('Intérprete', 'Para nuevas pestañas. PowerShell incluye bloques de comandos.', shell),
    row(
      'Carpeta inicial',
      'Para la primera pestaña. Las demás se abren en la carpeta de la sesión seleccionada. En blanco, tu carpeta personal.',
      startup,
    ),
    row('Pestañas', 'Cambia entre ambas posiciones con Ctrl + Mayús + B.', tabs),
    row(
      'Avisos de agentes',
      'Avisa cuando un agente termina o espera tu respuesta en una sesión que no estás viendo. La pestaña se marca siempre.',
      toggle('Avisos de agentes', prefs.notify, (v) => state.save({ notify: v })),
    ),
    row('Tamaño de letra', 'Aumenta con Ctrl + y reduce con Ctrl −', font),
    row('Cursor', 'Forma del cursor en el panel activo.', cursor),
    row('Renderizado', 'Si WebGL no está disponible, se utiliza el DOM.', renderer),
    row('Líneas de historial', 'Límite de desplazamiento de cada sesión.', lines),
    row(
      'Lector de pantalla',
      'Expone las líneas de la consola y anuncia la salida a las tecnologías de asistencia.',
      toggle('Modo de lector de pantalla', prefs.screenReader, (v) => state.save({ screenReader: v })),
    ),
    row(
      'Bienvenida',
      'Muestra los atajos al abrir una nueva pestaña.',
      toggle('Mostrar bienvenida', prefs.welcome, (v) => state.save({ welcome: v })),
    ),
    row(
      'Copiar al seleccionar',
      'Copia el texto al soltar el ratón en la terminal. También puedes usar Ctrl + C y Ctrl + V.',
      toggle('Copiar al seleccionar', prefs.copyOnSelect, (v) => state.save({ copyOnSelect: v })),
    ),
    row(
      'Cerrar las comillas',
      'En PowerShell, al abrir comillas añade las de cierre después del cursor.',
      toggle('Cerrar las comillas', prefs.closeQuotes, (v) => state.save({ closeQuotes: v })),
    ),
    row(
      'Reabrir al iniciar',
      'Recupera las pestañas de la última vez y retoma las conversaciones de Claude Code, Codex y Antigravity.',
      toggle('Reabrir al iniciar', prefs.restore, (v) => state.save({ restore: v })),
    ),
    row(
      'Confirmar el cierre',
      'Pregunta antes de cerrar una sesión con procesos abiertos.',
      toggle('Confirmar el cierre', prefs.confirmClose, (v) => state.save({ confirmClose: v })),
    ),
  )
  const search = button(
    'Buscar ahora',
    async () => {
      search.disabled = true
      await findUpdate(state, true)
      search.disabled = false
    },
    'secondary',
    RefreshCw,
  )
  const clear = button(
    'Borrar métricas',
    async () => {
      if (
        !(await confirmDialog(
          'Borrar todas las métricas',
          'Se borrarán las métricas de Nexo y se excluirán los turnos anteriores del historial local. Se conservarán los archivos de las demás aplicaciones. Esta acción es irreversible.',
          'Borrar datos',
          undefined,
          true,
        ))
      )
        return
      await invoke('clear_metrics')
      state.dispatchEvent(new Event('cleared'))
      state.dispatchEvent(new Event('usage'))
      note('Se han borrado las métricas.')
    },
    'secondary destructive',
    Trash2,
  )
  root.append(
    heading(
      'Ajustes',
      'Preferencias locales de Nexo Terminal.',
      el('div', 'version', 'v' + state.data.version),
    ),
    el('div', 'panel-title', el('h2', '', 'Proveedores'), refresh),
    providerList,
    el(
      'p',
      'footnote usage-note',
      icon(ShieldCheck, 16),
      'La detección consulta los catálogos sin enviar tareas. Cada CLI utiliza su propia cuenta y puede conservar el historial. Las cuotas se comprueban al enviar.',
    ),
    el('h2', 'group-label', 'Terminal'),
    terminal,
    el('h2', 'group-label', 'Comunicación entre agentes'),
    bridgeGroup(state),
    el('h2', 'group-label', 'Encargos de otras aplicaciones'),
    el(
      'div',
      'group',
      row(
        'Permisos de Claude Code',
        'En Manual te pide permiso para actuar. En Automático, Claude Code revisa cada acción y solo pregunta o bloquea en las que ve con riesgo. El texto del encargo puede ser de otra persona.',
        orders,
      ),
    ),
    el('h2', 'group-label', 'Actualizaciones'),
    el(
      'div',
      'group',
      row(
        'Actualizar automáticamente',
        'Busca versiones nuevas en GitHub al abrir Nexo y cada 6 horas, las descarga y comprueba su firma. No envía datos de uso y nunca reinicia sin preguntarte.',
        toggle('Actualizar automáticamente', prefs.updates, (v) => state.save({ updates: v })),
      ),
      row('Versión instalada', 'Tienes abierta la ' + state.data.version + '.', search),
    ),
    el('h2', 'group-label', icon(Database, 17), 'Datos locales'),
    el(
      'div',
      'group',
      row(
        'Analíticas de uso',
        'Nexo guarda el agente, el modelo, la duración, el estado, el consumo y las valoraciones de sus tareas. «Todo el equipo» también lee en memoria los registros de Codex, Claude Code, Antigravity (agy), OpenCode, Kimi, DeepSeek Harness, Warp, Ollama, LM Studio y DevIA. La base de métricas excluye títulos, mensajes y comandos.',
        clear,
      ),
    ),
    el(
      'p',
      'footnote',
      'El intérprete y los proveedores pueden mantener su propio historial según su configuración.',
    ),
  )
  $('#settings').replaceChildren(root)
}
