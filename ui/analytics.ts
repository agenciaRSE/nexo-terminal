import { invoke } from '@tauri-apps/api/core'
import {
  Activity,
  ArrowDown,
  ArrowRight,
  ArrowUp,
  ChartNoAxesColumn,
  ChevronDown,
  Clock3,
  Coins,
  Download,
  Layers,
  LoaderCircle,
  RefreshCw,
  ShieldCheck,
} from 'lucide'
import { $, button, el, empty, heading, icon, modal, note, select } from './dom.ts'
import {
  formatTime,
  formatTokens,
  inactiveProviders,
  orderGroups,
  rankValue,
  type RankBy,
} from './logic.ts'
import { modelName, providers, roles, statusLabel } from './meta.ts'
import type { State } from './state.ts'
import type { Agent, Group, Provider, Report, Stats } from './types.ts'

const priced = new Intl.NumberFormat('es-ES', {
  style: 'currency',
  currency: 'USD',
  maximumFractionDigits: 5,
})
const stamp = new Intl.DateTimeFormat('es-ES', {
  day: '2-digit',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
})
type By = 'models' | 'providers' | 'agents'
const groupTitle: Record<By, string> = { models: 'Modelos', providers: 'Proveedores', agents: 'Agentes' }
const colors = ['mint', 'blue', 'amber', 'coral', 'lavender']
function statsHeader(report: Report) {
  const s = report.summary
  function item(title: string, number: string, desc: string, glyph: typeof Layers) {
    return el(
      'div',
      'metric',
      el('div', 'metric-name', icon(glyph, 16), title),
      el('strong', '', number),
      el('small', '', desc),
    )
  }
  return el(
    'div',
    'metrics',
    item(
      'Tareas',
      formatTokens(report.tasks),
      `${s.calls} ${s.calls === 1 ? 'llamada' : 'llamadas'} · ${s.ok} ${s.ok === 1 ? 'correcta' : 'correctas'}`,
      Layers,
    ),
    item(
      'Tokens',
      s.measured ? formatTokens(s.tokens) : '—',
      s.measured
        ? `${formatTokens(s.input)} entrada · ${formatTokens(s.output)} salida`
        : 'Sin datos comunicados',
      Activity,
    ),
    item(
      'Tiempo medio',
      s.timed ? formatTime(s.meanMs) : '—',
      s.timed ? 'Percentil 95 · ' + formatTime(s.p95Ms) : 'Sin duraciones disponibles',
      Clock3,
    ),
    item(
      'Coste comunicado',
      s.billed ? priced.format(s.usd) : '—',
      s.billed ? `${s.billed} de ${s.calls} llamadas con coste` : 'Sin costes comunicados',
      Coins,
    ),
  )
}
type Measure = 'calls' | 'tokens' | 'meanMs' | 'usd'
function timeline(days: Group[]) {
  const panel = el('section', 'chart-panel')
  const details = el('span', 'chart-value')
  const metric = select<Measure>(
    'Métrica diaria',
    [
      ['calls', 'Llamadas'],
      ['tokens', 'Tokens'],
      ['meanMs', 'Tiempo medio'],
      ['usd', 'Coste comunicado'],
    ],
    'calls',
    (key) => {
      measure = key
      draw()
    },
  )
  const head = el('div', 'panel-title', el('h2', '', 'Actividad diaria'), details, metric)
  const chart = el('div', 'daily-chart')
  chart.role = 'group'
  chart.setAttribute('aria-label', 'Actividad por día. Usa las flechas para cambiar de fecha.')
  const tag = new Intl.DateTimeFormat('es-ES', { day: 'numeric', month: 'short' })
  const dayLabels = () => days.map((day) => tag.format(new Date(day.name + 'T12:00:00')))
  let values = dayLabels()
  let measure: Measure = 'calls'
  let selected = days.length - 1
  function display(day: Group) {
    const s = day.stats
    switch (measure) {
      case 'calls':
        return formatTokens(s.calls) + (s.calls === 1 ? ' llamada' : ' llamadas')
      case 'tokens':
        return s.measured ? formatTokens(s.tokens) + ' tokens' : 'Sin datos'
      case 'meanMs':
        return s.timed ? formatTime(s.meanMs) : 'Sin datos'
      case 'usd':
        return s.billed ? priced.format(s.usd) : 'Sin datos'
    }
  }
  function draw() {
    chart.replaceChildren()
    const max = Math.max(...days.map((d) => d.stats[measure])) || 1
    const buttons: HTMLButtonElement[] = []
    function inspect(index: number) {
      buttons[selected].tabIndex = -1
      buttons[selected].setAttribute('aria-pressed', 'false')
      selected = index
      buttons[index].tabIndex = 0
      buttons[index].setAttribute('aria-pressed', 'true')
      details.textContent = values[index] + ' · ' + display(days[index])
    }
    days.forEach((day, i) => {
      const pct = (day.stats[measure] * 100) / max
      const bar = el('div', 'bar' + (pct ? '' : ' is-empty'))
      bar.style.height = pct + '%'
      const label =
        days.length <= 7
          ? day.name.slice(8)
          : i % Math.ceil(days.length / 6) === Math.floor(days.length / 12)
            ? values[i]
            : ''
      const b = button('', () => inspect(i), 'date-bar')
      buttons.push(b)
      b.tabIndex = -1
      b.setAttribute('aria-label', day.name + ', ' + display(day))
      b.setAttribute('aria-pressed', 'false')
      b.append(el('div', 'bar-track', bar), el('span', '', label))
      b.onpointerenter = () => inspect(i)
      b.onfocus = () => inspect(i)
      b.onkeydown = (e) => {
        const target =
          e.key === 'Home'
            ? 0
            : e.key === 'End'
              ? days.length - 1
              : e.key === 'ArrowRight'
                ? i + 1
                : e.key === 'ArrowLeft'
                  ? i - 1
                  : null
        if (target !== null) {
          e.preventDefault()
          buttons[target]?.focus()
        }
      }
      chart.append(b)
    })
    inspect(selected)
  }
  draw()
  panel.append(head, chart)
  return {
    panel,
    update(next: Group[]) {
      const focused = chart.contains(document.activeElement)
      days = next
      values = dayLabels()
      draw()
      if (focused)
        chart.querySelector<HTMLButtonElement>('[tabindex="0"]')?.focus({ preventScroll: true })
    },
  }
}

function detail(g: Group, title: string, days: number) {
  const { dialog, body } = modal('Detalle de uso', 'stats-detail')
  const s = g.stats
  const lines = [
    ['En curso', formatTokens(s.running)],
    ['Llamadas completadas', formatTokens(s.ok) + ' de ' + formatTokens(s.calls)],
    ['Errores y cancelaciones', s.errors + ' / ' + s.cancelled],
    ['Tiempo medio', s.timed ? formatTime(s.meanMs) : '—'],
    ['Percentil 95', s.timed ? formatTime(s.p95Ms) : '—'],
    ['Tokens de entrada', formatTokens(s.measured ? s.input : null)],
    ['Tokens de salida', formatTokens(s.measured ? s.output : null)],
    ['Entrada en caché', formatTokens(s.cacheMeasured ? s.cached : null)],
    ['Coste comunicado', s.billed ? priced.format(s.usd) : '—'],
    ['Respuestas útiles', s.rated ? s.helpful + ' de ' + s.rated + ' valoradas' : 'Sin valoraciones'],
  ]
  const list = el('dl', 'detail-list')
  for (const [key, value] of lines) list.append(el('dt', '', key), el('dd', '', value))
  body.append(
    el('h3', '', title),
    el('p', 'muted', (g.provider ? providerName(g.provider) + ' · ' : '') + 'Últimos ' + days + ' días'),
    list,
    el(
      'p',
      'footnote',
      `Con tokens ${s.measured}/${s.calls} · Con coste ${s.billed}/${s.calls}`,
      s.ok > 0 && el('br'),
      s.ok > 0 &&
        `Duración registrada en ${s.timed} de ${s.ok} ${s.ok === 1 ? 'llamada completada' : 'llamadas completadas'}.`,
    ),
  )
  dialog.showModal()
}

const labels: Record<RankBy, string> = {
  calls: 'Llamadas',
  tokens: 'Tokens',
  meanMs: 'Tiempo medio',
  errors: 'Errores',
  usd: 'Coste informado',
  helpful: 'Útiles',
}
function statistic(s: Stats, key: RankBy, total: Stats) {
  const n = rankValue(s, key)
  if (n === null) return el('span', '', '—')
  if (key === 'calls') {
    const pct = total.calls ? Math.round((s.calls * 100) / total.calls) : 0
    return el('span', 'calls', formatTokens(s.calls), el('small', '', pct + ' %'))
  }
  if (key === 'meanMs') return el('span', '', formatTime(n))
  if (key === 'usd') return el('span', '', priced.format(n))
  if (key === 'helpful') return el('span', '', s.helpful + ' de ' + s.rated)
  return el('span', '', formatTokens(n))
}
// Only the average time puts the smallest figure first.
function sortIcon(by: RankBy) {
  return by === 'meanMs' ? ArrowUp : ArrowDown
}
function ranking(
  groups: Group[],
  by: By,
  total: Stats,
  days: number,
  order: RankBy,
  sort: (by: RankBy) => void,
) {
  const table = el('div', 'ranking')
  table.dataset.order = order
  const keys: RankBy[] = ['calls', 'tokens', 'meanMs', 'errors']
  const columns = [order, ...keys.filter((k) => k !== order)].slice(0, 4)
  const scale =
    order === 'meanMs'
      ? Math.max(...groups.map((g) => g.stats.meanMs))
      : order === 'helpful'
        ? 1
        : rankValue(total, order)
  const head = el(
    'div',
    'ranking-line ranking-head',
    el('span', '', groupTitle[by]),
    ...columns.map((k) => {
      const b = button(labels[k], () => sort(k), 'rank-sort', k === order ? sortIcon(k) : undefined)
      b.title = 'Ordenar por ' + labels[k].toLowerCase()
      b.setAttribute('aria-pressed', String(k === order))
      return b
    }),
  )
  table.append(head)
  for (const [i, g] of orderGroups(groups, order).entries()) {
    const s = g.stats
    const value = rankValue(s, order)
    const pct = scale && value !== null ? (value * 100) / scale : 0
    const name =
      by === 'agents'
        ? roles[g.name as Agent]?.name
        : by === 'providers'
          ? providerName(g.name as Provider)
          : modelName(g.name)
    const bar = el('span', 'rank-fill ' + colors[i % colors.length])
    bar.style.width = pct + '%'
    const row = button(
      '',
      () => detail(g, name, days),
      'ranking-line data-row',
      undefined,
      'Ver detalle de ' + name,
    )
    row.removeAttribute('aria-label')
    row.append(
      el(
        'span',
        'rank-name',
        el(
          'span',
          'rank-title',
          el('strong', by === 'providers' ? '' : 'ellipsis', name),
          g.provider && el('small', '', providerName(g.provider)),
        ),
        el('span', 'rank-track', bar),
      ),
      ...columns.map((k) => statistic(s, k, total)),
    )
    table.append(row)
  }
  if (by === 'providers') {
    const missing = inactiveProviders(groups)
    if (missing.length) {
      const names = new Intl.ListFormat('es-ES').format(missing.map(providerName))
      table.append(
        el(
          'p',
          'footnote missing-providers',
          'Sin actividad registrada en este periodo para ' + names + '.',
        ),
      )
    }
  }
  return table
}

function providerName(id: Provider) {
  return id === 'antigravity' ? 'Antigravity (agy)' : providers[id]
}

function recent(report: Report, expanded: boolean, expand: () => void) {
  const box = el('section', 'report-section recent')
  const summary = el(
    'div',
    'panel-title',
    el('h2', '', 'Últimas llamadas'),
    el(
      'span',
      'muted',
      `${report.summary.errors} ${report.summary.errors === 1 ? 'error' : 'errores'} · ${report.summary.cancelled} ${report.summary.cancelled === 1 ? 'cancelada' : 'canceladas'}`,
    ),
  )
  const list = el('div', 'recent-list')
  const rows = report.recent.map((r) =>
    el(
      'div',
      'recent-line',
      el('time', '', stamp.format(new Date(r.started))),
      el(
        'span',
        'ellipsis',
        r.origin === 'local'
          ? 'Historial local'
          : r.origin === 'terminal'
            ? 'Terminal Nexo'
            : roles[r.agent].name,
      ),
      el('span', 'ellipsis', r.model === 'default' ? providers[r.provider] : modelName(r.model)),
      el('span', 'result ' + r.status, r.status === 'running' ? 'En curso' : statusLabel[r.status]),
      r.origin === 'local' && !r.duration && r.status !== 'running'
        ? el('span', 'elapsed', '—')
        : elapsed(r.started, r.duration, r.status === 'running'),
    ),
  )
  list.append(...(expanded ? rows : rows.slice(0, 6)))
  box.append(summary, list)
  if (!expanded && rows.length > 6) {
    const show = button(
      'Ver más llamadas',
      () => {
        expand()
        list.append(...rows.slice(6))
        show.remove()
      },
      'more',
      ChevronDown,
    )
    box.append(show)
  }
  return box
}
function elapsed(started: number, duration: number, running: boolean) {
  const item = el('span', 'elapsed', formatTime(duration))
  if (running) item.dataset.started = String(started)
  return item
}

export class Analytics {
  private panel = $('#analytics')
  private days = 7
  private device = true
  private poll = 0
  private fingerprint = ''
  private by: By = 'models'
  private order: RankBy = 'calls'
  private seq = 0
  private clock = 0
  private render?: (data: Report) => void
  private launch: () => void

  constructor(state: State, launch: () => void) {
    this.launch = launch
    state.addEventListener('usage', () => {
      if (state.page === 'analytics') void this.refresh()
    })
    state.addEventListener('page', () => {
      if (state.page !== 'analytics') {
        this.seq++
        window.clearTimeout(this.poll)
        window.clearInterval(this.clock)
      }
    })
  }
  private async refresh() {
    const seq = ++this.seq
    window.clearTimeout(this.poll)
    try {
      const data = await invoke<Report>('report', { days: this.days, device: this.device })
      if (seq !== this.seq) return
      this.poll = window.setTimeout(() => void this.refresh(), 3000)
      const fingerprint = JSON.stringify(data, (key, value) => (key === 'duration' ? undefined : value))
      if (this.fingerprint === fingerprint) return
      this.fingerprint = fingerprint
      this.render?.(data)
      window.clearInterval(this.clock)
      if (data.summary.running)
        this.clock = window.setInterval(() => {
          for (const span of this.panel.querySelectorAll<HTMLElement>('[data-started]'))
            span.textContent = formatTime(Math.max(0, Date.now() - Number(span.dataset.started)))
        }, 1000)
    } catch (error) {
      if (seq !== this.seq) return
      window.clearInterval(this.clock)
      this.fingerprint = ''
      this.panel.replaceChildren(
        empty(
          'No se pudieron leer las métricas',
          String(error),
          Activity,
          button('Reintentar', () => this.show(), 'secondary', RefreshCw),
        ),
      )
    }
  }

  show() {
    this.fingerprint = ''
    const holder = el('div', 'page-body')
    const scope = select(
      'Origen de actividad',
      [
        ['device', 'Todo el equipo'],
        ['nexo', 'Solo Nexo'],
      ],
      this.device ? 'device' : 'nexo',
      (v) => {
        this.device = v === 'device'
        this.show()
        this.panel.querySelector<HTMLSelectElement>('[aria-label="Origen de actividad"]')?.focus()
      },
    )
    const period = select(
      'Periodo',
      [
        ['7', 'Últimos 7 días'],
        ['30', 'Últimos 30 días'],
        ['90', 'Últimos 90 días'],
      ],
      String(this.days),
      (v) => {
        this.days = Number(v)
        this.show()
        this.panel.querySelector<HTMLSelectElement>('[aria-label="Periodo"]')?.focus()
      },
    )
    const download = button(
      'Exportar CSV',
      async () => {
        const path = await invoke<string>('export_csv', { days: this.days, device: this.device })
        note('Informe guardado en ' + path)
      },
      'secondary',
      Download,
    )
    download.disabled = true
    const headingRow = heading(
      'Analíticas',
      this.device
        ? 'Nexo e historiales de este equipo.'
        : 'Terminal, asistente y comparaciones de Nexo.',
      el('div', 'row-actions activity-filters', scope, period, download),
    )
    const live = el('span', 'live-usage')
    live.role = 'status'
    live.hidden = true
    headingRow.querySelector('h1')!.append(live)
    const loading = el(
      'div',
      'loading',
      icon(LoaderCircle),
      this.device ? 'Leyendo los historiales de este equipo…' : 'Leyendo actividad…',
    )
    holder.append(headingRow, loading)
    this.panel.replaceChildren(holder)
    const noteText = el(
      'p',
      'footnote usage-note',
      icon(ShieldCheck, 16),
      this.device
        ? 'Incluye los turnos registrados por Nexo y los historiales compatibles de otras aplicaciones. Cada turno se cuenta una vez. Una raya indica que falta el dato.'
        : 'Incluye solo tareas registradas por Nexo. Cada sesión de Comparar cuenta como una tarea. Segunda opinión incluye dos llamadas.',
    )
    let metrics: HTMLElement = loading
    let report: Report
    let chart: ReturnType<typeof timeline> | undefined
    let expanded = false
    let last: HTMLElement | undefined
    const title = el('div', 'segmented')
    const order = select<RankBy>(
      'Orden de la clasificación',
      [
        ['calls', 'Más llamadas'],
        ['tokens', 'Más tokens'],
        ['meanMs', 'Menor tiempo medio'],
        ['errors', 'Más errores'],
        ['usd', 'Mayor coste comunicado'],
        ['helpful', 'Mejor valoración'],
      ],
      this.order,
      (key) => {
        this.order = key
        draw()
      },
    )
    const sort = el('label', 'rank-order', el('span', '', 'Ordenar por'), order)
    const ranks = el('section', 'report-section ranks', el('div', 'ranks-head', title, sort))
    const rows = el('div', 'rank-rows')
    ranks.append(rows)
    const draw = () => {
      for (const tab of title.querySelectorAll('button'))
        tab.setAttribute('aria-pressed', String(tab.dataset.by === this.by))
      const focused = rows.contains(document.activeElement)
        ? (document.activeElement as HTMLElement).title
        : null
      rows.replaceChildren(
        ranking(report[this.by], this.by, report.summary, this.days, this.order, (key) => {
          this.order = key
          order.value = key
          draw()
        }),
      )
      if (focused)
        Array.from(rows.querySelectorAll('button'))
          .find((b) => b.title === focused)
          ?.focus({ preventScroll: true })
      if (!report[this.by].some((g) => rankValue(g.stats, this.order) !== null)) {
        const text =
          this.order === 'helpful'
            ? 'Todavía no hay valoraciones en este periodo.'
            : 'No se ha comunicado esta métrica en el periodo elegido.'
        rows.prepend(el('p', 'footnote', text))
      }
    }
    for (const key of ['models', 'agents', 'providers'] as const) {
      const b = button(groupTitle[key], () => {
        this.by = key
        draw()
      })
      b.dataset.by = key
      title.append(b)
    }

    this.render = (data) => {
      report = data
      if (this.device && data.external) {
        const times =
          data.external === 1
            ? '1 turno del historial local'
            : formatTokens(data.external) + ' turnos del historial local'
        const n = data.providers.length
        headingRow.querySelector('p')!.textContent =
          n + (n === 1 ? ' proveedor activo' : ' proveedores activos') + ' · ' + times
      } else if (this.device)
        headingRow.querySelector('p')!.textContent = 'Nexo e historiales de este equipo.'
      if (!holder.isConnected) this.panel.replaceChildren(holder)
      const next = statsHeader(data)
      metrics.replaceWith(next)
      metrics = next
      const n = data.summary.running
      live.hidden = false
      const status = n ? n + ' en curso' : 'En directo'
      if (live.textContent !== status) live.textContent = status
      download.disabled = !data.summary.calls
      if (!data.summary.calls) {
        chart = undefined
        last = undefined
        holder.replaceChildren(
          headingRow,
          metrics,
          empty(
            this.device
              ? 'Todavía no hay actividad en este periodo'
              : 'Nexo no ha registrado tareas en este periodo',
            this.device
              ? 'Consulta al asistente con un modelo local o de la nube, o inicia una sesión con un agente compatible.'
              : 'Las versiones anteriores no registraban los turnos de la terminal. Puedes consultarlos en el historial del equipo.',
            ChartNoAxesColumn,
            this.device
              ? button('Abrir el asistente', this.launch, 'primary', ArrowRight)
              : button(
                  'Ver historial del equipo',
                  () => {
                    this.device = true
                    this.show()
                    this.panel
                      .querySelector<HTMLSelectElement>('[aria-label="Origen de actividad"]')
                      ?.focus()
                  },
                  'primary',
                  ArrowRight,
                ),
          ),
          noteText,
        )
        return
      }
      const newList = recent(data, expanded, () => {
        expanded = true
      })
      const focused = last?.contains(document.activeElement)
      if (!chart || !last) {
        chart = timeline(data.days)
        holder.replaceChildren(headingRow, metrics, chart.panel, ranks, newList, noteText)
      } else {
        chart.update(data.days)
        last.replaceWith(newList)
      }
      last = newList
      if (focused) last.querySelector('button')?.focus({ preventScroll: true })
      draw()
    }
    void this.refresh()
  }
}
