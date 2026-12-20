import { ArrowRight, FileText, FolderCode, Paperclip, Plus, Settings2, X } from 'lucide'
import { attachDialog } from './agent-options.ts'
import { button, el, ib, select } from './dom.ts'
import { agents, modelLabel, providers, roleIcon, roles } from './meta.ts'
import {
  allowedModels,
  suggest,
  validateComparison,
  type Brief,
  type Choice,
  type Target,
} from './compare-logic.ts'
import type { State } from './state.ts'
import type { Workspace } from './workspace.ts'

export class CompareForm {
  root = el('div', 'compare-form')
  private state: State
  private workspace: Workspace
  private choices: Choice[] = []
  private customized = false
  private prompt = el('textarea')
  private context = ''
  private attachment = el('div', 'compare-attachment')
  private sessions = el('div', 'compare-rows')
  private error = el('p', 'warn')
  private output: Brief['output'] = 'project'
  private launch = button('Comparar', () => this.submit(), 'primary', ArrowRight)
  private cost = el('small')
  private start: (brief: Brief, targets: Target[]) => Promise<void>

  constructor(state: State, workspace: Workspace, start: CompareForm['start']) {
    this.state = state
    this.workspace = workspace
    this.start = start
    const format = el('div', 'segmented compare-format')
    format.setAttribute('role', 'group')
    format.setAttribute('aria-label', 'Tipo de resultado')
    const help = el('p')
    const draw = () => {
      for (const b of format.querySelectorAll('button'))
        b.setAttribute('aria-pressed', String(b.dataset.format === this.output))
      const project = this.output === 'project'
      help.textContent = project
        ? 'Compara proyectos de hasta 64 archivos de texto y 128 KiB por versión.'
        : 'Compara las respuestas en paralelo, sin compartir borradores ni historial.'
      this.prompt.placeholder = project
        ? 'Ej. Crea una lista de tareas en HTML, CSS y JavaScript con filtros y guardado local.'
        : 'Ej. Revisa el código adjunto y propón una solución con pruebas.'
    }
    for (const key of ['project', 'answer'] as const) {
      const project = key === 'project'
      const b = button(
        project ? 'Proyecto' : 'Respuesta',
        () => {
          this.output = key
          draw()
        },
        '',
        project ? FolderCode : FileText,
      )
      b.dataset.format = key
      format.append(b)
    }
    draw()
    this.prompt.rows = 4
    this.prompt.maxLength = 16384
    this.prompt.setAttribute('aria-label', 'Tarea común')
    this.prompt.oninput = () => this.check()
    this.prompt.onkeydown = (event) => {
      if (event.ctrlKey && event.key === 'Enter' && !event.repeat && !event.isComposing) {
        event.preventDefault()
        this.launch.click()
      }
    }
    this.drawAttachment()
    this.error.setAttribute('role', 'status')
    this.launch.title = 'Comparar · Ctrl + Intro'
    this.root.append(
      el(
        'section',
        'compare-brief',
        el('div', 'panel-title', el('h2', '', 'Tarea común'), format),
        help,
        this.prompt,
        this.attachment,
      ),
      this.sessions,
      this.error,
      el('div', 'compare-start', this.cost, this.launch),
    )
    this.refresh()
    state.addEventListener('models', () => {
      if (!this.customized) this.choices = []
      this.refresh()
    })
    this.sessions.addEventListener('change', () => {
      this.customized = true
    })
    state.addEventListener('prefs', (e) => {
      if ('provider' in (e as CustomEvent).detail) {
        this.choices = []
        this.customized = false
        this.refresh()
      }
    })
  }
  clear() {
    this.prompt.value = ''
    this.context = ''
    this.drawAttachment()
    this.check()
  }
  focus() {
    this.prompt.focus({ preventScroll: true })
  }
  private drawAttachment() {
    const attach = button(
      this.context ? 'Editar contexto' : 'Adjuntar contexto',
      () => {
        attachDialog(this.workspace.active, this.context, (text) => {
          this.context = text
          this.drawAttachment()
          this.focus()
        })
      },
      'mini',
      Paperclip,
    )
    this.attachment.replaceChildren(attach)
    if (this.context) {
      this.attachment.append(
        el('small', '', this.context.length + ' caracteres'),
        ib(X, 'Quitar contexto', () => {
          this.context = ''
          this.drawAttachment()
          this.focus()
        }),
      )
    }
  }
  private get models() {
    return allowedModels(this.state.data.models, this.state.prefs.provider)
  }
  private check() {
    const prompt = this.prompt.value.trim()
    const warning = this.models.length ? validateComparison(this.choices, this.models, prompt) : ''
    this.error.textContent = warning
    this.error.hidden = !warning
    this.launch.disabled = !prompt || !!warning || !this.models.length
    this.cost.textContent = this.models.length
      ? this.choices.length + ' llamadas independientes. Cada una puede consumir cuota.'
      : 'Configura al menos un modelo para empezar.'
  }
  private refresh() {
    const models = this.models
    const provider = this.state.prefs.provider
    const label = provider ? 'Solo ' + providers[provider] : 'Todos los proveedores'
    this.sessions.replaceChildren()
    const settings = button(label, () => this.state.show('settings'), 'mini', Settings2)
    this.sessions.append(el('div', 'panel-title', el('h2', '', 'Sesiones'), settings))
    if (!models.length) {
      this.sessions.append(
        el(
          'div',
          'compare-unavailable',
          el(
            'p',
            '',
            this.state.refreshing
              ? 'Buscando modelos…'
              : 'No hay modelos disponibles para esta selección.',
          ),
          button('Ver proveedores', () => this.state.show('settings'), 'secondary', Settings2),
        ),
      )
      this.check()
      return
    }
    while (this.choices.length < 2) this.choices.push(suggest(this.choices, models))
    const list = el('div', 'group')
    this.choices.forEach((choice, index) => {
      const letter = 'ABCD'[index]
      const glyph = el('span', '', roleIcon(choice.agent))
      const agent = select(
        'Agente ' + letter,
        agents.map((a) => [a, roles[a].name] as const),
        choice.agent,
        (value) => {
          choice.agent = value
          glyph.replaceChildren(roleIcon(value))
          this.check()
        },
      )
      const options = models.map((m) => [m.key, modelLabel(m)] as const)
      if (!models.some((m) => m.key === choice.model))
        options.unshift([choice.model, 'No disponible · ' + choice.model])
      const model = select('Modelo ' + letter, options, choice.model, (value) => {
        choice.model = value
        this.check()
      })
      const row = el(
        'div',
        'compare-row',
        el('span', 'compare-letter', letter),
        el('label', 'field', 'Agente', el('span', 'compare-agent', glyph, agent)),
        el('label', 'field', 'Modelo', model),
      )
      if (this.choices.length > 2)
        row.append(
          ib(X, 'Quitar sesión ' + letter, () => {
            this.choices.splice(index, 1)
            this.refresh()
            this.sessions.querySelector<HTMLButtonElement>('.compare-add')?.focus()
          }),
        )
      list.append(row)
    })
    this.sessions.append(list)
    if (this.choices.length < 4)
      this.sessions.append(
        button(
          'Añadir sesión',
          () => {
            this.customized = true
            this.choices.push(suggest(this.choices, models))
            this.refresh()
            this.sessions.querySelector<HTMLSelectElement>('.compare-row:last-child select')?.focus()
          },
          'mini compare-add',
          Plus,
        ),
      )
    this.check()
  }
  private async submit() {
    this.check()
    if (this.launch.disabled) return
    const targets = this.choices.map(({ agent, model }) => ({
      agent,
      model: this.models.find((m) => m.key === model)!,
    }))
    await this.start(
      {
        prompt: this.prompt.value.trim(),
        context: this.context,
        output: this.output,
        shell: this.workspace.active?.shell.name ?? 'PowerShell',
      },
      targets,
    )
  }
}
