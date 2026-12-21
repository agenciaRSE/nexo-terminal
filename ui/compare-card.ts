import { invoke } from '@tauri-apps/api/core'
import { Clipboard, Download, LoaderCircle, RotateCcw, Square, Star, Terminal } from 'lucide'
import { nextRequestId } from './agent-stream.ts'
import { projectBody, responseBody } from './compare-content.ts'
import { button, confirmDialog, copy, el, ib, icon, note } from './dom.ts'
import { formatTime, formatTokens } from './logic.ts'
import { rating } from './messages.ts'
import { modelLabel, modelName, roleIcon, roles, statusLabel } from './meta.ts'
import type { Target } from './compare-logic.ts'
import type { AgentEvent, Project } from './types.ts'

type Actions = {
  changed: () => void
  rated: () => void
  retry: () => Promise<void>
  select: (path: string) => void
  favorite: () => void
  open: (path: string) => void
}

type Finish = Extract<AgentEvent, { kind: 'finish' }>
function metrics({ duration, usage }: Finish) {
  const { input, output, usd } = usage
  const tokens = input === null || output === null ? null : input + output
  const cost =
    usd === null ? '—' : new Intl.NumberFormat('es-ES', { maximumFractionDigits: 6 }).format(usd)
  const data = el(
    'div',
    'compare-metrics',
    el('span', '', formatTime(duration)),
    el('span', '', formatTokens(tokens) + ' tokens'),
    el('span', '', cost + ' USD'),
  )
  data.title =
    'Duración, tokens y coste comunicado por el proveedor. La raya indica un dato desconocido.'
  return data
}

export class ResultCard {
  readonly id = nextRequestId()
  readonly target: Target
  readonly root = el('article', 'compare-card')
  readonly letter: string
  project?: Project
  status?: Finish['status']
  saved = ''
  saving = false
  private text = ''
  private started = false
  private stopping = false
  private actions: Actions
  private model = el('strong')
  private live = el('div', 'compare-state loading', icon(LoaderCircle, 14), 'Preparando…')
  private stopButton = button('Detener', () => this.cancel(), 'mini', Square)
  private star = ib(Star, 'Marcar como favorita', () => this.actions.favorite())
  private body = el('div', 'message-content compare-body')
  private partial = el('pre', 'partial')
  private tools = el('div', 'compare-controls')
  private meta = el('div', 'compare-info')
  private frame = 0
  private visiblePath?: string
  private last?: Finish
  private error?: string

  constructor(letter: string, target: Target, actions: Actions) {
    this.letter = letter
    this.target = target
    this.actions = actions
    this.model.textContent = modelLabel(target.model)
    this.root.setAttribute('aria-label', 'Sesión ' + letter + ' · ' + this.model.textContent)
    this.star.hidden = true
    this.mark(false)
    this.stopButton.setAttribute('aria-label', 'Detener sesión ' + letter)
    this.body.tabIndex = 0
    this.body.setAttribute('role', 'region')
    this.body.setAttribute('aria-label', 'Resultado ' + letter)
    this.body.append(this.partial)
    this.meta.append(this.live, this.stopButton)
    this.root.append(
      el(
        'div',
        'compare-identity',
        el('span', 'compare-letter', letter),
        el('div', '', this.model, el('small', '', roleIcon(target.agent), roles[target.agent].name)),
        this.star,
      ),
      this.meta,
      this.body,
      this.tools,
    )
  }
  mark(selected: boolean) {
    this.root.classList.toggle('is-favorite', selected)
    this.star.setAttribute('aria-pressed', String(selected))
    this.star.title = selected ? 'Quitar favorita' : 'Marcar como favorita'
    this.star.setAttribute('aria-label', this.star.title + ' · ' + this.letter)
  }
  async cancel() {
    if (this.status) return
    this.stopping = true
    this.stopButton.disabled = true
    this.live.replaceChildren('Deteniendo…')
    if (!this.started) return
    try {
      await invoke('cancel', { id: this.id })
    } catch (e) {
      this.stopButton.disabled = this.stopping = false
      this.live.replaceChildren('En curso')
      note(e)
    }
  }
  receive(event: AgentEvent) {
    if (this.status) return
    if (event.kind === 'start') {
      this.started = true
      if (this.stopping) void this.cancel()
      else this.live.replaceChildren(icon(LoaderCircle, 14), 'En curso')
    } else if (event.kind === 'text') {
      if (!this.text && !this.stopping) this.live.replaceChildren(icon(LoaderCircle, 14), 'En curso')
      this.text += event.delta
      if (!this.frame)
        this.frame = requestAnimationFrame(() => {
          this.frame = 0
          this.partial.textContent = this.text.slice(-4000)
          this.body.scrollTop = this.body.scrollHeight
        })
    } else if (event.kind === 'project') this.project = event.project
    else if (event.kind === 'notice') note(event.message)
    else if (event.kind === 'progress') {
      if (!this.stopping) this.live.replaceChildren(icon(LoaderCircle, 14), event.message)
    } else if (event.kind === 'finish') this.finish(event)
  }
  fail(message: string) {
    if (!this.status) this.finish(undefined, message)
  }
  private finish(event?: Finish, error?: string) {
    cancelAnimationFrame(this.frame)
    this.last = event
    this.status = event?.status ?? 'error'
    const ok = this.status === 'ok'
    const message = error ?? event?.error
    this.error = message ?? undefined
    if (event && event.model !== this.target.model.id) {
      this.model.textContent = modelName(event.model)
      this.model.title = 'Modelo solicitado · ' + modelLabel(this.target.model)
    }
    this.meta.replaceChildren(el('span', this.status, statusLabel[this.status]))
    if (event) this.meta.append(metrics(event))
    this.body.replaceChildren()
    if (!ok) {
      this.project = undefined
      if (message) this.body.append(el('div', 'inline-error', message))
      if (this.text) this.body.append(responseBody(this.text, false))
      this.tools.append(button('Reintentar', this.actions.retry, 'secondary', RotateCcw))
    } else {
      this.star.hidden = false
      if (event?.task != null)
        this.tools.append(rating(event.task, this.target.agent, this.actions.rated))
      if (this.project)
        this.tools.append(button('Guardar proyecto', () => this.save(), 'secondary', Download))
      else this.body.append(responseBody(this.text, true))
    }
    this.body.scrollTop = 0
    this.actions.changed()
  }
  showFile(path: string, changes?: Set<number>) {
    if (!this.project || this.status !== 'ok') return
    if (!path && this.visiblePath === path) return
    const scroll = this.visiblePath === path ? this.body.scrollTop : 0
    this.visiblePath = path
    this.body.replaceChildren(projectBody(this.project, path, this.actions.select, changes))
    this.body.scrollTop = scroll
  }
  get favorite() {
    return this.star.getAttribute('aria-pressed') === 'true'
  }
  result() {
    const { agent, model } = this.target
    const measured = this.last
    const usage = measured?.usage
    const report = [
      roles[agent].name + ' · ' + modelLabel(model) + (this.favorite ? ' · Favorita' : ''),
      measured && measured.model !== model.id ? 'Modelo comunicado · ' + measured.model : '',
      statusLabel[this.status ?? 'error'],
      measured ? 'Duración · ' + measured.duration + ' ms' : '',
      usage
        ? 'Tokens de entrada · ' + (usage.input ?? '—') + ' | Salida · ' + (usage.output ?? '—')
        : '',
      usage?.usd != null ? 'Coste comunicado · ' + usage.usd + ' USD' : '',
      this.error,
      this.project?.summary ?? this.text,
    ]
      .filter(Boolean)
      .join('\n')
    return { label: model.id, files: this.project?.files ?? [], report }
  }
  private async save() {
    if (this.saving || !this.project) return
    this.saving = true
    const { files } = this.project
    try {
      if (
        !(await confirmDialog(
          'Guardar versión ' + this.letter,
          'Nexo creará una carpeta nueva en Descargas. Revisa los archivos del modelo antes de ejecutar el proyecto.',
          'Guardar',
          files.map((f) => f.path).join('\n'),
        ))
      )
        return
      const label = this.letter + '-' + this.target.model.id
      this.saved = await invoke<string>('save_results', { results: { kind: 'project', label, files } })
      this.tools.querySelector('.secondary')?.remove()
      this.tools.append(
        ib(Clipboard, 'Copiar ruta', () => copy(this.saved)),
        button('Abrir en Terminal', () => this.actions.open(this.saved), 'secondary', Terminal),
      )
      this.root.append(el('small', 'compare-saved', this.saved))
      note('Versión ' + this.letter + ' guardada en Descargas.')
    } finally {
      this.saving = false
    }
  }
}
