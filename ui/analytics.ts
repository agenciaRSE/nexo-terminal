import { invoke } from '@tauri-apps/api/core'
import {
  Activity,
  ArrowRight,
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
import { formatTime, formatTokens, orderGroups, rankValue, type RankBy } from './logic.ts'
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
      s.ok ? formatTime(s.meanMs) : '—',
      s.ok ? 'Percentil 95 · ' + formatTime(s.p95Ms) : 'Solo llamadas correctas',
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
  const values = days.map((day) => tag.format(new Date(day.name + 'T12:00:00')))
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
        return s.ok ? formatTime(s.meanMs) : 'Sin datos'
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
  return panel
}

function detail(g: Group, title: string, days: number) {
  const { dialog, body } = modal('Detalle de uso', 'stats-detail')
  const s = g.stats
  const lines = [
    ['Llamadas completadas', formatTokens(s.ok) + ' de ' + formatTokens(s.calls)],
    ['Errores y cancelaciones', s.errors + ' / ' + s.cancelled],
    ['Tiempo medio', s.ok ? formatTime(s.meanMs) : '—'],
    ['Percentil 95', s.ok ? formatTime(s.p95Ms) : '—'],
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
    el('p', 'muted', (g.provider ? providers[g.provider] + ' · ' : '') + 'Últimos ' + days + ' días'),
    list,
    el(
      'p',
      'footnote',
      'Hay datos de tokens para ' +
        s.measured +
        ' de ' +
        s.calls +
        ' llamadas y de coste para ' +
        s.billed +
        '. Los tiempos se calculan sobre las completadas.',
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
function ranking(groups: Group[], by: By, total: Stats, days: number, order: RankBy) {
  const table = el('div', 'ranking')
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
    ...columns.map((k) => el('span', '', labels[k])),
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
          ? providers[g.name as Provider]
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
          el('strong', 'ellipsis', name),
          g.provider && el('small', '', providers[g.provider]),
        ),
        el('span', 'rank-track', bar),
      ),
      ...columns.map((k) => statistic(s, k, total)),
    )
    table.append(row)
  }
  return table
}

function recent(report: Report) {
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
      el('span', 'ellipsis', roles[r.agent].name),
      el('span', 'ellipsis', modelName(r.model)),
      el('span', 'result ' + r.status, statusLabel[r.status]),
      el('span', 'elapsed', formatTime(r.duration)),
    ),
  )
  list.append(...rows.slice(0, 6))
  box.append(summary, list)
  if (rows.length > 6) {
    const show = button(
      'Ver más llamadas',
      () => {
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
export class Analytics {
  private panel = $('#analytics')
  private days = 7
  private by: By = 'models'
  private order: RankBy = 'calls'
  private seq = 0
  private launch: () => void
  constructor(state: State, launch: () => void) {
    this.launch = launch
    state.addEventListener('usage', () => {
      if (state.page === 'analytics') void this.show()
    })
  }
  async show() {
    const seq = ++this.seq
    const holder = el('div', 'page-body')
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
        void this.show()
      },
    )
    const download = button(
      'Exportar CSV',
      async () => {
        const path = await invoke<string>('export_csv', { days: this.days })
        note('Informe guardado en ' + path)
      },
      'secondary',
      Download,
    )
    download.disabled = true
    holder.append(
      heading(
        'Analíticas',
        'Uso de los agentes y modelos en este equipo.',
        el('div', 'row-actions', period, download),
      ),
    )
    const loading = el('div', 'loading', icon(LoaderCircle), 'Leyendo actividad…')
    holder.append(loading)
    this.panel.replaceChildren(holder)
    try {
      const data = await invoke<Report>('report', { days: this.days })
      if (seq !== this.seq) return
      loading.remove()
      holder.append(statsHeader(data))
      if (!data.summary.calls) {
        holder.append(
          empty(
            'Todavía no hay actividad en este periodo',
            'Cuando consultes a un agente, aquí podrás comparar modelos, tiempos y consumo.',
            ChartNoAxesColumn,
            button('Abrir el asistente', this.launch, 'primary', ArrowRight),
          ),
        )
      } else {
        download.disabled = false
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
          rows.replaceChildren(ranking(data[this.by], this.by, data.summary, this.days, this.order))
          if (!data[this.by].some((g) => rankValue(g.stats, this.order) !== null)) {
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
        draw()
        holder.append(timeline(data.days), ranks, recent(data))
      }
      holder.append(
        el(
          'p',
          'footnote usage-note',
          icon(ShieldCheck, 16),
          'Los datos quedan en el equipo. Cada sesión de Comparar cuenta como una tarea. Segunda opinión incluye dos llamadas en una tarea. Los tokens en caché se cuentan una sola vez.',
        ),
      )
    } catch (error) {
      loading.replaceWith(
        empty(
          'No se pudieron leer las métricas',
          String(error),
          Activity,
          button('Reintentar', () => this.show(), 'secondary', RefreshCw),
        ),
      )
    }
  }
}
