import { locale, t, tr } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import {
  FolderOpen,
  Globe,
  LoaderCircle,
  Maximize2,
  Play,
  Replace,
  RotateCcw,
  Square,
  Star,
  Terminal,
} from 'lucide'
import { nextRequestId } from './agent-stream.ts'
import { projectBody, responseBody } from './compare-content.ts'
import { answerFiles, LETTERS, previewPages, type Target } from './compare-logic.ts'
import { Stage, type Device } from './compare-preview.ts'
import { button, el, ib, icon, note } from './dom.ts'
import { formatTime, formatTokens } from './logic.ts'
import { rating } from './messages.ts'
import { modelLabel, modelName, roleIcon, roles, statusLabel } from './meta.ts'
import type { Agent, AgentEvent, Model, Project, ProjectFile } from './types.ts'

type Actions = {
  finished: () => void
  rated: () => void
  retry: (partial: string) => Promise<void>
  change: () => Promise<void>
  zoom: () => void
  select: (path: string) => void
  favorite: () => void
  saved: (page?: string) => Promise<unknown>
  terminal: () => void
}
export type View = { mode: 'preview' | 'code'; path: string; device: Device }

type Finish = Extract<AgentEvent, { kind: 'finish' }>
/** What is saved to show the card again in another session. */
export type SavedCard = {
  agent: Agent
  model: Model
  text: string
  project?: Project
  finish?: Finish
  error?: string
}
function metrics({ duration, usage }: Finish) {
  const { input, output, usd } = usage
  const tokens = input === null || output === null ? null : input + output
  const cost =
    usd === null ? '—' : new Intl.NumberFormat(locale, { maximumFractionDigits: 6 }).format(usd)
  const data = el(
    'div',
    'compare-metrics',
    el('span', '', formatTime(duration)),
    el('span', '', formatTokens(tokens) + ' tokens'),
    el('span', '', cost + ' USD'),
  )
  data.title = t(
    'Duración, tokens y coste comunicado por el proveedor. La raya indica un dato desconocido.',
  )
  return data
}

export class ResultCard {
  readonly id = nextRequestId()
  readonly target: Target
  readonly root = el('article', 'compare-card')
  readonly letter: string
  project?: Project
  status?: Finish['status']
  readonly slot: number
  stored = false
  text = ''
  private files: ProjectFile[] = []
  pages: string[] = []
  private phase = t('Preparando…')
  private clock = 0
  private started = false
  private stopping = false
  private actions: Actions
  private model = el('strong')
  private elapsed = el('span', 'compare-clock')
  private label = el('span', '', this.phase)
  private live = el('div', 'compare-state loading', icon(LoaderCircle, 14), this.label, this.elapsed)
  private stopButton = button(t('Detener'), () => this.cancel(), 'mini', Square)
  private star = ib(Star, t('Marcar como favorita'), () => this.actions.favorite())
  private body = el('div', 'message-content compare-body')
  private partial = el('pre', 'partial')
  private tools = el('div', 'compare-controls')
  private meta = el('div', 'compare-info')
  private frame = 0
  private shown?: string
  private view?: Stage
  private last?: Finish
  private error?: string

  constructor(slot: number, target: Target, actions: Actions, partial = '') {
    this.slot = slot
    this.letter = LETTERS[slot]
    // Only whole lines are continued. See resumable() in src/projects.rs.
    this.text = partial.slice(0, partial.lastIndexOf('\n') + 1)
    this.partial.textContent = this.text.slice(-4000)
    const letter = this.letter
    this.target = target
    this.actions = actions
    this.model.textContent = modelLabel(target.model)
    this.root.setAttribute('aria-label', t('Sesión {0} · {1}', letter, this.model.textContent))
    this.star.hidden = true
    this.mark(false)
    this.stopButton.setAttribute('aria-label', t('Detener sesión {0}', letter))
    this.body.tabIndex = 0
    this.body.setAttribute('role', 'region')
    this.body.setAttribute('aria-label', t('Resultado {0}', letter))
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
    this.star.title = selected ? t('Quitar favorita') : t('Marcar como favorita')
    this.star.setAttribute('aria-label', this.star.title + ' · ' + this.letter)
  }
  static restore(slot: number, saved: SavedCard, actions: Actions) {
    const { agent, model, finish } = saved
    const card = new ResultCard(slot, { agent, model }, actions)
    card.text = saved.text
    card.project = saved.project
    card.stored = true
    // The measurement was rated, or not, when it was made.
    card.finish(finish && { ...finish, task: null }, saved.error)
    return card
  }
  get name() {
    return this.letter + ' · ' + this.model.textContent
  }
  /** Text that another call can continue. */
  get resumable() {
    return !!this.status && this.status !== 'ok' && this.text.includes('\n')
  }
  private say(text: string) {
    this.phase = text
    this.label.textContent = text
  }
  async cancel() {
    if (this.status) return
    this.stopping = true
    this.stopButton.disabled = true
    this.label.textContent = t('Deteniendo…')
    if (!this.started) return
    try {
      await invoke('cancel', { id: this.id })
    } catch (e) {
      this.stopButton.disabled = this.stopping = false
      this.say(this.phase)
      note(e)
    }
  }
  receive(event: AgentEvent) {
    if (this.status) return
    if (event.kind === 'start') {
      this.started = true
      const from = Date.now()
      this.clock = window.setInterval(() => {
        this.elapsed.textContent = formatTime(Math.floor((Date.now() - from) / 1000) * 1000)
      }, 1000)
      if (this.stopping) void this.cancel()
      else this.say(t('En curso'))
    } else if (event.kind === 'text') {
      if (this.phase !== t('En curso') && !this.stopping) this.say(t('En curso'))
      this.text += event.delta
      if (!this.frame)
        this.frame = requestAnimationFrame(() => {
          this.frame = 0
          this.partial.textContent = this.text.slice(-4000)
          this.body.scrollTop = this.body.scrollHeight
        })
    } else if (event.kind === 'whole') this.text = event.text
    else if (event.kind === 'project') this.project = event.project
    else if (event.kind === 'notice') note(event.message)
    else if (event.kind === 'progress') {
      if (!this.stopping) this.say(tr(event.message))
    } else if (event.kind === 'finish') this.finish(event)
  }
  fail(message: string) {
    if (!this.status) this.finish(undefined, message)
  }
  private finish(event?: Finish, error?: string) {
    cancelAnimationFrame(this.frame)
    clearInterval(this.clock)
    this.last = event
    this.status = event?.status ?? 'error'
    const ok = this.status === 'ok'
    this.error = error ?? event?.error ?? undefined
    if (event && event.model !== this.target.model.id) {
      this.model.textContent = modelName(event.model)
      this.model.title = t('Modelo solicitado · {0}', modelLabel(this.target.model))
    }
    this.meta.replaceChildren(el('span', this.status, statusLabel[this.status]))
    if (event) this.meta.append(metrics(event))
    if (!ok) this.project = undefined
    this.files = this.project?.files ?? answerFiles(this.text)
    this.pages = previewPages(this.files)
    if (ok) {
      this.star.hidden = false
      if (event?.task != null)
        this.tools.append(rating(event.task, this.target.agent, this.actions.rated))
    } else {
      if (this.resumable) {
        const go = button(t('Continuar'), () => this.actions.retry(this.text), 'secondary', Play)
        go.title = t('Completar el texto recibido con el mismo modelo')
        this.tools.append(go)
      }
      const again = button(t('Reintentar'), () => this.actions.retry(''), 'secondary', RotateCcw)
      again.title = t('Empezar de nuevo con el mismo modelo')
      this.tools.append(again, button(t('Cambiar modelo'), this.actions.change, 'secondary', Replace))
    }
    this.actions.finished()
  }
  /** Buttons that need the files on disk. */
  drawSaved() {
    this.tools.querySelector('.compare-open')?.remove()
    if (!this.stored) return
    this.tools.append(
      el(
        'div',
        'compare-open',
        this.pages.length > 0 && ib(Globe, t('Abrir en el navegador'), () => this.browse()),
        ib(FolderOpen, t('Abrir carpeta'), () => this.actions.saved()),
        ib(Terminal, t('Abrir en Terminal'), this.actions.terminal),
      ),
    )
  }
  private pick(path: string) {
    return this.pages.includes(path) ? path : this.pages[0]
  }
  browse(path = '') {
    return this.actions.saved(this.pick(path))
  }
  stage(path: string, device: Device) {
    return new Stage(this.slot, this.files, this.pick(path), t('Vista previa {0}', this.name), device)
  }
  show(view: View, changes?: Set<number>) {
    if (!this.status) return
    const page = view.mode === 'preview' ? this.pick(view.path) : undefined
    const path = this.project ? view.path : ''
    const key = page ? 'page ' + page : 'code ' + path
    // Another session ending must not reload a page that is already in use.
    if (this.shown === key && (page || !path)) return this.view?.resize(view.device)
    const scroll = this.shown === key ? this.body.scrollTop : 0
    this.shown = key
    this.view = page ? this.stage(page, view.device) : undefined
    this.body.classList.toggle('has-page', !!page)
    this.body.replaceChildren()
    if (this.error) this.body.append(el('div', 'inline-error', tr(this.error)))
    if (this.view)
      this.body.append(
        this.view.root,
        ib(Maximize2, t('Ampliar vista previa {0}', this.letter), this.actions.zoom, 'preview-zoom'),
      )
    else if (this.project)
      this.body.append(projectBody(this.project, path, this.actions.select, changes))
    else if (this.text) this.body.append(responseBody(this.text, this.status === 'ok'))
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
      roles[agent].name + ' · ' + modelLabel(model) + (this.favorite ? t(' · Favorita') : ''),
      measured && measured.model !== model.id ? t('Modelo comunicado · {0}', measured.model) : '',
      statusLabel[this.status ?? 'error'],
      measured ? t('Duración · {0} ms', measured.duration) : '',
      usage ? t('Tokens de entrada · {0} | Salida · {1}', usage.input ?? '—', usage.output ?? '—') : '',
      usage?.usd != null ? t('Coste comunicado · {0} USD', usage.usd) : '',
      this.error,
      this.project?.summary ?? this.text,
    ]
      .filter(Boolean)
      .join('\n')
    const view: SavedCard = {
      agent,
      model,
      text: this.project ? '' : this.text,
      project: this.project,
      finish: measured,
      error: this.error,
    }
    return { label: model.id, files: this.files, report, view }
  }
}
