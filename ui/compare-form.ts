import { t, tr } from './i18n.ts'
import { ArrowRight, FileText, FolderCode, Paperclip, Plus, RefreshCw, Settings2, X } from 'lucide'
import { attachDialog } from './agent-options.ts'
import { button, el, ib, select } from './dom.ts'
import { PromptHistory } from './prompt-history.ts'
import { agents, modelName, providers, roleIcon, roles } from './meta.ts'
import {
  allowedModels,
  formChoices,
  providerChoices,
  switchProvider,
  suggest,
  validateComparison,
  type Brief,
  type Choice,
  type Target,
} from './compare-logic.ts'
import type { State } from './state.ts'
import type { Provider } from './types.ts'
import type { Workspace } from './workspace.ts'

export class CompareForm {
  root = el('div', 'compare-form')
  private state: State
  private workspace: Workspace
  private choices: Choice[] = []
  private customized = false
  private prompt = el('textarea')
  private prompts = new PromptHistory()
  private context = ''
  private attachment = el('div', 'compare-attachment')
  private sessions = el('div', 'compare-rows')
  private error = el('p', 'warn')
  private output: Brief['output'] = 'project'
  private drawFormat: () => void
  private launch = button(t('Comparar'), () => this.submit(), 'primary', ArrowRight)
  private cost = el('small')
  private start: (brief: Brief, targets: Target[]) => Promise<void>

  constructor(state: State, workspace: Workspace, start: CompareForm['start']) {
    this.state = state
    this.workspace = workspace
    this.start = start
    const format = el('div', 'segmented compare-format')
    format.setAttribute('role', 'group')
    format.setAttribute('aria-label', t('Tipo de resultado'))
    const help = el('p')
    const draw = () => {
      for (const b of format.querySelectorAll('button'))
        b.setAttribute('aria-pressed', String(b.dataset.format === this.output))
      const project = this.output === 'project'
      help.textContent = project
        ? t('Compara proyectos de hasta 64 archivos de texto y 512 KiB por versión.')
        : t('Cada sesión recibe la misma tarea, sin compartir borradores ni historial.')
      this.prompt.placeholder = project
        ? t('Ej. Crea una lista de tareas en HTML, CSS y JavaScript con filtros y guardado local.')
        : t('Ej. Revisa el código adjunto y propón una solución con pruebas.')
    }
    for (const key of ['project', 'answer'] as const) {
      const project = key === 'project'
      const b = button(
        project ? t('Proyecto') : t('Respuesta'),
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
    this.drawFormat = draw
    draw()
    this.prompt.rows = 4
    this.prompt.maxLength = 16384
    this.prompt.setAttribute('aria-label', t('Tarea común'))
    this.prompt.setAttribute(
      'aria-description',
      t('Usa las flechas arriba y abajo para recuperar tareas comparadas y volver al borrador.'),
    )
    this.prompt.oninput = () => this.check()
    this.prompt.onkeydown = (event) => {
      this.prompts.handle(event, this.prompt)
      if (
        event.ctrlKey &&
        !event.altKey &&
        !event.shiftKey &&
        !event.metaKey &&
        event.key === 'Enter' &&
        !event.repeat &&
        !event.isComposing &&
        event.keyCode !== 229
      ) {
        event.preventDefault()
        this.launch.click()
      }
    }
    this.drawAttachment()
    this.error.setAttribute('role', 'status')
    this.launch.title = t('Comparar · Ctrl + Intro')
    this.root.append(
      el(
        'section',
        'compare-brief',
        el('div', 'panel-title', el('h2', '', t('Tarea común')), format),
        help,
        this.prompt,
        this.attachment,
      ),
      this.sessions,
      this.error,
      el('div', 'compare-start', this.cost, this.launch),
    )
    this.refresh()
    state.addEventListener('detecting', () => this.refresh())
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
  remember(text: string) {
    this.prompts.remember(text)
  }
  /** Brings back the task and the sessions of a saved comparison. */
  fill(brief: Brief, choices: Choice[]) {
    // An unsent draft stays one arrow away.
    this.prompts.remember(this.prompt.value.trim())
    this.prompts.remember(brief.prompt)
    this.prompt.value = brief.prompt
    this.context = brief.context
    this.output = brief.output
    this.choices = formChoices(choices, this.state.prefs.provider)
    this.customized = true
    this.drawFormat()
    this.drawAttachment()
    this.refresh()
  }
  clear() {
    this.prompts.clear()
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
      this.context ? t('Editar contexto') : t('Adjuntar contexto'),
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
        el('small', '', t('{0} caracteres', this.context.length)),
        ib(X, t('Quitar contexto'), () => {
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
    const models = this.models
    const pending = this.choices.some((c) =>
      this.state.data.models.some((m) => m.key === c.model && m.unavailable),
    )
    const warning = models.length && !pending ? validateComparison(this.choices, models, prompt) : ''
    this.error.textContent = warning
    this.error.hidden = !warning
    this.launch.disabled = !prompt || pending || !!warning || !models.length
    const disk = this.choices.filter((c) => c.model.startsWith('local:gguf/')).length
    this.cost.textContent = models.length
      ? disk === this.choices.length
        ? t('Los modelos GGUF se cargan de uno en uno para ahorrar memoria.')
        : t('{0} llamadas independientes. Cada proveedor puede consumir cuota.', this.choices.length)
      : t('Configura al menos un modelo para empezar.')
  }
  private refresh() {
    const models = this.models
    const provider = this.state.prefs.provider
    const catalog = this.state.data.models
    const label = provider ? t('Solo {0}', providers[provider]) : t('Todos los proveedores')
    this.sessions.replaceChildren()
    const settings = button(label, () => this.state.show('settings'), 'mini', Settings2)
    const detect = button(
      this.state.refreshing ? t('Buscando…') : t('Detectar de nuevo'),
      async () => {
        await this.state.refresh()
        this.sessions.querySelector<HTMLButtonElement>('.detect-models')?.focus({ preventScroll: true })
      },
      'mini detect-models',
      RefreshCw,
    )
    detect.disabled = this.state.refreshing
    this.sessions.append(
      el('div', 'panel-title', el('h2', '', t('Sesiones')), el('div', 'row-actions', settings, detect)),
    )
    if (!models.length) {
      this.sessions.append(
        el(
          'div',
          'compare-unavailable',
          el(
            'p',
            '',
            this.state.refreshing
              ? t('Buscando modelos…')
              : tr(
                  catalog.find((m) => (!provider || m.provider === provider) && m.unavailable)
                    ?.unavailable ?? t('No hay modelos disponibles para esta selección.'),
                ),
          ),
          button(t('Ver proveedores'), () => this.state.show('settings'), 'secondary', Settings2),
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
        t('Agente {0}', letter),
        agents.map((a) => [a, roles[a].name] as const),
        choice.agent,
        (value) => {
          choice.agent = value
          glyph.replaceChildren(roleIcon(value))
          this.check()
        },
      )
      const current = choice.model.split(':', 1)[0] as Provider
      const source = select(
        t('Proveedor {0}', letter),
        providerChoices(catalog, provider, choice.model).map((p) => {
          const count = models.filter((m) => m.provider === p).length
          const status = count
            ? String(count)
            : catalog.some((m) => m.provider === p)
              ? t('Configurar')
              : t('No disponible')
          return [p, providers[p] + ' · ' + status] as const
        }),
        current,
        (value) => {
          const next = switchProvider(
            catalog,
            this.choices.filter((c) => c !== choice),
            value,
            choice.agent,
          )
          if (!next) return
          this.customized = true
          choice.model = next
          this.refresh()
          this.sessions
            .querySelector<HTMLSelectElement>(`[aria-label="${t('Proveedor {0}', letter)}"]`)
            ?.focus({ preventScroll: true })
        },
      )
      source.disabled = !!provider
      const group = catalog.filter((m) => m.provider === current)
      const byKey = new Map(group.map((m) => [m.key, m]))
      const options = group.map(
        (m) =>
          [
            m.key,
            m.unavailable && m.id === 'default' ? t('Sin configurar') : (m.label ?? modelName(m.id)),
          ] as const,
      )
      if (!byKey.has(choice.model))
        options.unshift([choice.model, t('No disponible · {0}', choice.model)])
      const model = select(t('Modelo {0}', letter), options, choice.model, (value) => {
        choice.model = value
        model.title = model.selectedOptions[0].text
        if (!byKey.get(value)?.unavailable) {
          row.querySelector('.compare-unconfigured')?.remove()
          source.removeAttribute('aria-describedby')
          model.removeAttribute('aria-describedby')
        }
        this.check()
      })
      model.title = model.selectedOptions[0]?.text ?? t('Modelo {0}', letter)
      const ready = group.some((m) => !m.unavailable)
      model.disabled = !ready && group.length <= 1
      for (const option of model.options) {
        const entry = byKey.get(option.value)
        if (!entry || (ready && entry.unavailable)) option.disabled = true
      }
      const row = el(
        'div',
        'compare-row',
        el('span', 'compare-letter', letter),
        el('label', 'field', t('Agente'), el('span', 'compare-agent', glyph, agent)),
        el('label', 'field', t('Proveedor'), source),
        el('label', 'field', t('Modelo'), model),
      )
      if (this.choices.length > 2)
        row.append(
          ib(X, t('Quitar sesión {0}', letter), () => {
            this.choices.splice(index, 1)
            this.refresh()
            this.sessions.querySelector<HTMLButtonElement>('.compare-add')?.focus()
          }),
        )
      const reason = byKey.get(choice.model)?.unavailable
      if (reason) {
        const hint = el('p', 'warn compare-unconfigured', tr(reason))
        hint.id = 'provider-hint-' + letter
        hint.setAttribute('role', 'status')
        source.setAttribute('aria-describedby', hint.id)
        model.setAttribute('aria-describedby', hint.id)
        row.append(hint)
      }
      list.append(row)
    })
    this.sessions.append(list)
    if (this.choices.length < 4)
      this.sessions.append(
        button(
          t('Añadir sesión'),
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
