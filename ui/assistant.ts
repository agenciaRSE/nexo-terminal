import { t, tr } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import {
  ArrowUp,
  ArrowUpRight,
  CheckCheck,
  ChevronDown,
  ChevronRight,
  FileCode2,
  FolderSearch,
  GitBranch,
  PanelRightClose,
  Paperclip,
  Plus,
  Route,
  Sparkles,
  Square,
  Terminal,
  X,
} from 'lucide'
import { $, button, confirmDialog, el, ib, icon, note } from './dom.ts'
import { historyFor, limitUtf8 } from './logic.ts'
import { modelLabel, roleIcon, roles, strategies } from './meta.ts'
import { attachDialog, optionsDialog, type Choice } from './agent-options.ts'
import { collectEvents, nextRequestId } from './agent-stream.ts'
import { Message } from './messages.ts'
import { PromptHistory } from './prompt-history.ts'
import type { State } from './state.ts'
import type { Workspace } from './workspace.ts'
import type { Agent, AgentEvent, Exchange, Plan, Request, Status } from './types.ts'

const small = matchMedia('(max-width: 899px)')
export class Assistant {
  root = $('#assistant')
  private state: State
  private workspace: Workspace
  private thread = el('div', 'thread')
  private prompt = el('textarea')
  private prompts = new PromptHistory()
  private transcript: Exchange[] = []
  private attachment = ''
  private attachRow = el('div', 'attachment')
  private attach = ib(Paperclip, t('Adjuntar contexto'), () => this.editAttachment())
  private send = ib(ArrowUp, t('Enviar · Intro'), () => this.submit(), 'send')
  private routeLine = el('div', 'route-line')
  private picker = button('', () => this.options(), 'picker')
  private start = ib(Plus, t('Nueva conversación'), () => this.clear())
  private choice: Choice = { agent: null, model: null, review: false }
  private current?: Plan
  private previousDestinations: string[] = []
  private pending = 0
  private sequence = 0
  private running?: number
  private compactOpen = false
  private autoScroll = true
  private checking = false
  get busy() {
    return this.running !== undefined || this.checking
  }
  get open() {
    return small.matches ? this.compactOpen : this.state.prefs.panel
  }
  constructor(state: State, workspace: Workspace) {
    this.state = state
    this.workspace = workspace
    const header = el(
      'div',
      'assistant-head',
      icon(Sparkles, 17),
      el('strong', '', t('Asistente')),
      el('span', 'spacer'),
      this.start,
      ib(PanelRightClose, t('Cerrar asistente'), () => this.show(false)),
    )
    this.prompt.rows = 2
    this.prompt.maxLength = 16384
    this.prompt.placeholder = t('Escribe una tarea o pregunta…')
    this.prompt.setAttribute('aria-label', t('Tarea para el asistente'))
    this.prompt.setAttribute(
      'aria-description',
      t('Usa las flechas arriba y abajo para recuperar mensajes enviados y volver al borrador.'),
    )
    this.prompt.oninput = () => {
      this.resize()
      this.changed()
    }
    this.prompt.onkeydown = (e) => {
      this.prompts.handle(e, this.prompt)
      if (
        e.key === 'Enter' &&
        !e.shiftKey &&
        !e.altKey &&
        !e.metaKey &&
        !e.isComposing &&
        e.keyCode !== 229
      ) {
        e.preventDefault()
        this.send.click()
      }
      if (e.key === 'Escape') {
        e.preventDefault()
        if (small.matches) this.show(false)
        else this.workspace.focus()
      }
    }
    this.thread.setAttribute('role', 'region')
    this.thread.setAttribute('aria-label', t('Conversación actual'))
    this.thread.tabIndex = 0
    this.thread.onscroll = () => {
      this.autoScroll = this.thread.scrollHeight - this.thread.scrollTop - this.thread.clientHeight < 80
    }
    this.routeLine.setAttribute('aria-live', 'polite')
    const footer = el(
      'div',
      'composer',
      this.routeLine,
      el(
        'div',
        'compose-box',
        this.attachRow,
        this.prompt,
        el('div', 'compose-tools', this.attach, this.picker, el('span', 'spacer'), this.send),
      ),
    )
    this.root.append(header, this.thread, footer)
    this.empty()
    this.redraw()
    this.layout()
    $('#veil').onclick = () => this.show(false)
    small.addEventListener('change', () => this.layout())
    state.addEventListener('prefs', () => {
      this.layout()
      this.changed()
    })
    state.addEventListener('models', () => this.changed())
    state.addEventListener('cleared', () => {
      this.thread.querySelectorAll('.rating').forEach((e) => e.remove())
      this.changed()
    })
  }
  private empty() {
    const items: [typeof Terminal, string, string][] = [
      [FolderSearch, t('Encontrar archivos grandes'), roles.shell.example],
      [
        GitBranch,
        t('Preparar un commit'),
        t(
          '¿Cómo reviso los cambios de Git y preparo un commit sin incluir archivos nuevos por accidente?',
        ),
      ],
      [
        FileCode2,
        t('Crear un script de PowerShell'),
        t(
          'Escribe un script de PowerShell que resuma los tipos de archivo y su tamaño en la carpeta actual.',
        ),
      ],
    ]
    const examples = el('div', 'examples')
    for (const [glyph, label, text] of items) {
      const b = button(label, () => this.fill(text), 'example', glyph)
      b.append(icon(ArrowUpRight, 15))
      examples.append(b)
    }
    const area = el(
      'div',
      'ask-empty',
      el('div', 'assistant-glyph', icon(Route, 23)),
      el('h2', '', t('¿En qué trabajamos?')),
      el(
        'p',
        '',
        t('Describe la tarea y Nexo elegirá el agente y el modelo. Puedes cambiarlos antes de enviar.'),
      ),
      examples,
    )
    const directory = button(t('Ver los 5 agentes'), () => this.state.show('agents'), 'agent-link')
    directory.prepend(
      el(
        'span',
        'agents-mini',
        ...(['shell', 'code', 'debug', 'review', 'plan'] as Agent[]).map((a) => roleIcon(a)),
      ),
    )
    directory.append(icon(ChevronRight, 14))
    area.append(directory)
    this.thread.replaceChildren(area)
    this.start.disabled = true
  }
  private resize() {
    this.prompt.style.height = 'auto'
    this.prompt.style.height = Math.min(170, this.prompt.scrollHeight) + 'px'
  }
  private layout() {
    $('#terminal').classList.toggle('panel-open', this.open)
    this.root.inert = !this.open
    $('#workspace').inert = small.matches && this.open
    if (this.open) requestAnimationFrame(() => this.resize())
  }
  show(open = true) {
    if (small.matches) this.compactOpen = open
    else if (this.state.prefs.panel !== open) this.state.save({ panel: open })
    this.layout()
    if (open) this.prompt.focus()
    else this.workspace.focus()
  }
  fill(text: string, agent: Agent | null = null) {
    if (this.busy) return note(t('Espera a que termine el agente.'))
    this.choice.agent = agent
    this.state.show('terminal')
    this.show()
    this.prompts.reset()
    this.prompt.value = text
    this.resize()
    this.changed()
    this.prompt.focus()
  }
  editAttachment(value = this.attachment, diagnose = false) {
    if (this.busy) return note(t('Espera a que termine el agente.'))
    this.state.show('terminal')
    this.show()
    attachDialog(
      this.workspace.active,
      value,
      (text) => {
        this.attachment = text
        if (diagnose) {
          this.choice.agent = 'debug'
          if (!this.prompt.value.trim()) {
            this.prompts.reset()
            this.prompt.value = t(
              'Diagnostica el fallo del comando adjunto y propón una forma de comprobar la solución.',
            )
          }
        }
        this.resize()
        this.changed()
        this.prompt.focus()
      },
      diagnose,
    )
  }
  private options() {
    optionsDialog(this.state, this.choice, (choice) => {
      this.choice = choice
      this.changed()
      this.prompt.focus()
    })
  }
  private request(): Request {
    return {
      prompt: this.prompt.value.trim(),
      context: this.attachment,
      conversation: historyFor(this.transcript),
      shell: this.workspace.active?.shell.name ?? 'PowerShell',
      agent: this.choice.agent,
      model: this.choice.model,
      provider: this.state.prefs.provider,
      review: this.choice.review,
      strategy: this.state.prefs.strategy,
    }
  }
  private redraw() {
    const { agent, review } = this.choice
    const chosen = this.state.data.models.find((m) => m.key === this.choice.model && !m.unavailable)
    const missing = this.choice.model && !chosen
    const mode = missing
      ? t('Modelo no disponible')
      : agent
        ? roles[agent].name
        : chosen
          ? modelLabel(chosen)
          : t('Automático')
    this.picker.replaceChildren(
      agent ? roleIcon(agent) : icon(Route, 15),
      el('span', 'ellipsis', mode),
      icon(ChevronDown, 14),
    )
    this.picker.title = missing
      ? t('No disponible · {0}', this.choice.model)
      : t('Agente y modelo · {0}', strategies[this.state.prefs.strategy].label)
    this.picker.setAttribute('aria-label', t('Elegir agente, modelo y revisión'))
    if (review) this.picker.append(icon(CheckCheck, 15))
    this.attachRow.hidden = !this.attachment
    if (this.attachment)
      this.attachRow.replaceChildren(
        button(
          t('Contexto · {0} caracteres', this.attachment.length),
          () => this.editAttachment(),
          'mini',
          Paperclip,
        ),
        ib(X, t('Quitar adjunto'), () => {
          this.attachment = ''
          this.changed()
        }),
      )
    this.attach.disabled = this.picker.disabled = this.prompt.disabled = this.busy
    this.start.disabled =
      this.busy ||
      !(
        this.thread.querySelector('.question') ||
        this.prompt.value ||
        this.attachment ||
        this.choice.agent ||
        this.choice.model ||
        this.choice.review
      )
    this.send.disabled = (!this.busy && (!this.prompt.value.trim() || !!missing)) || this.checking
    this.send.classList.toggle('stopping', this.running !== undefined)
    const label = this.running !== undefined ? t('Detener respuesta') : t('Enviar · Intro')
    this.send.title = label
    this.send.setAttribute('aria-label', label)
    this.send.replaceChildren(icon(this.running !== undefined ? Square : ArrowUp, 18))
  }
  changed() {
    if (this.busy) return
    const pinned = this.choice.model
    const allowed = this.state.prefs.provider
    if (pinned && allowed && !pinned.startsWith(allowed + ':')) {
      this.choice.model = null
      note(t('Se ha restablecido el modelo automático para el proveedor elegido.'))
    }
    this.redraw()
    const seq = ++this.sequence
    window.clearTimeout(this.pending)
    this.current = undefined
    const req = this.request()
    if (!req.prompt) {
      const connected = this.state.data.models.some(
        (m) => !m.unavailable && (!req.provider || m.provider === req.provider),
      )
      this.routeLine.replaceChildren(
        connected
          ? el(
              'span',
              'privacy',
              icon(Paperclip, 13),
              this.transcript.length
                ? t('Se incluyen los turnos recientes del chat.')
                : t('La salida de la terminal solo se envía si la adjuntas.'),
            )
          : button(t('Configurar proveedores'), () => this.state.show('settings'), 'mini', ArrowUpRight),
      )
      return
    }
    this.routeLine.replaceChildren(el('span', 'muted', t('Seleccionando agente…')))
    this.pending = window.setTimeout(async () => {
      try {
        const plan = await invoke<Plan>('preview', { request: req })
        if (seq !== this.sequence) return
        this.current = plan
        this.drawPlan(plan)
      } catch (e) {
        if (seq === this.sequence) this.routeLine.replaceChildren(el('span', 'warn', tr(e)))
      }
    }, 125)
  }
  private drawPlan(plan: Plan) {
    this.routeLine.replaceChildren(
      ...plan.steps.map((s) => {
        const row = el(
          'div',
          'route-step',
          roleIcon(s.agent),
          el('strong', '', roles[s.agent].name),
          icon(ChevronRight, 13),
          el('span', 'ellipsis', modelLabel(s.model)),
        )
        row.title = tr(plan.reason) + '. ' + tr(s.reason) + '.'
        return row
      }),
    )
  }
  private bottom() {
    if (this.autoScroll) this.thread.scrollTop = this.thread.scrollHeight
  }
  private async submit() {
    if (this.running !== undefined) {
      await invoke('cancel', { id: this.running }).catch(note)
      return
    }
    const request = this.request()
    if (!request.prompt || this.checking) return
    this.checking = true
    this.redraw()
    window.clearTimeout(this.pending)
    this.sequence++
    let plan = this.current
    try {
      const noPreview = !plan
      if (!plan) plan = await invoke<Plan>('preview', { request })
      this.drawPlan(plan)
      const providers = Array.from(new Set(plan.steps.map((s) => s.model.provider)))
      const transferring =
        request.conversation.length > 0 && providers.some((p) => !this.previousDestinations.includes(p))
      if (noPreview || transferring || request.review) {
        const prompt = plan.steps
          .map((s) => roles[s.agent].name + ' · ' + modelLabel(s.model))
          .join(' → ')
        const detail = [
          prompt,
          transferring ? t('Se incluirán turnos recientes de esta conversación en otro proveedor.') : '',
          request.review ? t('La segunda llamada incluye el borrador del primer agente.') : '',
        ]
          .filter(Boolean)
          .join('\n')
        if (!(await confirmDialog(t('Confirmar el envío'), detail, t('Enviar tarea')))) return
      }
      this.previousDestinations = providers
      this.checking = false
      await this.execute(request, plan)
    } catch (error) {
      note(error)
    } finally {
      this.checking = false
      this.running = undefined
      this.changed()
      if (this.open && this.state.page === 'terminal' && !document.querySelector('dialog[open]'))
        this.prompt.focus()
    }
  }
  private async execute(request: Request, plan: Plan) {
    const id = nextRequestId()
    this.running = id
    this.prompts.remember(request.prompt)
    this.thread.querySelector('.ask-empty')?.remove()
    const question = el('div', 'question', limitUtf8(request.prompt, 16384))
    if (request.context) question.append(el('small', '', icon(Paperclip, 13), t('Contexto adjunto')))
    this.thread.append(question)
    this.autoScroll = true
    const reload = () => {
      this.attachment = request.context
      this.fill(request.prompt, request.agent)
    }
    this.prompt.value = ''
    this.attachment = ''
    this.resize()
    this.redraw()
    let message: Message | undefined
    const receive = (event: AgentEvent) => {
      if (event.kind === 'end') return true
      if (id !== this.running) return false
      if (event.kind === 'start') {
        this.state.dispatchEvent(new Event('usage'))
        message = new Message(
          event.step,
          () => this.bottom(),
          (s) => {
            if (small.matches) this.show(false)
            if (!this.workspace.active) return note(t('Abre una sesión de terminal.'))
            this.workspace.active.insert(s)
          },
          event.index > 0,
        )
        this.thread.append(message.root)
      } else if (event.kind === 'text') message?.append(event.delta)
      else if (event.kind === 'progress') message?.progress(tr(event.message))
      else if (event.kind === 'notice') note(event.message)
      else if (event.kind === 'finish') {
        message?.finish(event, () => {
          this.state.dispatchEvent(new Event('usage'))
          this.changed()
        })
        this.state.dispatchEvent(new Event('usage'))
      }
      this.bottom()
      return false
    }
    try {
      const status = await collectEvents<AgentEvent, Status>(
        'ask',
        {
          id,
          request,
          expected: plan.steps.map((s) => s.model.key),
        },
        receive,
      )
      if (status === 'ok' && message) {
        this.transcript = historyFor([
          ...this.transcript,
          { question: request.prompt, answer: message.text },
        ])
      } else this.thread.append(button(t('Recuperar tarea'), reload, 'retry'))
    } catch (e) {
      this.thread.append(el('p', 'inline-error', tr(e)), button(t('Recuperar tarea'), reload, 'retry'))
    }
    while (this.thread.childElementCount > 55) this.thread.firstElementChild?.remove()
    this.bottom()
  }
  private async clear() {
    if (
      !(await confirmDialog(
        t('Nueva conversación'),
        t(
          'Se descartarán los mensajes y volverás a la asignación automática. Se conservarán el proveedor permitido y las métricas.',
        ),
        t('Empezar de nuevo'),
      ))
    )
      return
    this.transcript = []
    this.prompts.clear()
    this.choice = { agent: null, model: null, review: false }
    this.previousDestinations = []
    this.prompt.value = ''
    this.attachment = ''
    this.resize()
    this.empty()
    this.changed()
    this.prompt.focus()
  }
}
