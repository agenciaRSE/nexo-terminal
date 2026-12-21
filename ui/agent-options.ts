import { Check, ChevronRight, Paperclip, Route } from 'lucide'
import { button, el, icon, modal, note, select, toggle } from './dom.ts'
import { limitUtf8 } from './logic.ts'
import { allowedModels } from './compare-logic.ts'
import { agents, modelLabel, providers, roleIcon, roles, strategies, tiers } from './meta.ts'
import type { State } from './state.ts'
import type { Agent, Strategy } from './types.ts'
import type { Pane } from './pane.ts'

export type Choice = { agent: Agent | null; model: string | null; review: boolean }
export function optionsDialog(state: State, current: Choice, save: (next: Choice) => void) {
  const { dialog, body } = modal('Asignación de la tarea', 'route-dialog')
  let agent = current.agent
  let review = current.review
  let strategy = state.prefs.strategy
  const allowed = allowedModels(state.data.models, state.prefs.provider)
  const model = select(
    'Modelo',
    [
      ['', 'Automático según la tarea'],
      ...allowed.map((m) => [m.key, modelLabel(m) + ' · ' + tiers[m.tier]] as const),
    ],
    current.model ?? '',
    () => {},
  )
  if (current.model && !allowed.some((m) => m.key === current.model)) {
    const previous = el('option', '', 'No disponible · ' + current.model)
    previous.value = current.model
    previous.disabled = true
    model.prepend(previous)
    model.value = current.model
  }
  const mode = select<Strategy>(
    'Prioridad',
    (['fast', 'balanced', 'quality'] as const).map((s) => [s, strategies[s].label]),
    strategy,
    (s) => {
      strategy = s
    },
  )
  const list = el('div', 'option-list')
  const buttons: HTMLButtonElement[] = []
  for (const a of [null, ...agents]) {
    const b = button(
      '',
      () => {
        agent = a
        buttons.forEach((x) => x.setAttribute('aria-pressed', String(x === b)))
      },
      'option-row',
    )
    b.setAttribute('aria-pressed', String(current.agent === a))
    b.append(
      a ? roleIcon(a) : el('span', 'role-icon shell', icon(Route, 15)),
      el(
        'div',
        '',
        el('strong', '', a ? roles[a].name : 'Automático'),
        el('small', '', a ? roles[a].detail : 'Detecta qué necesitas a partir del mensaje.'),
      ),
      icon(Check, 16),
    )
    buttons.push(b)
    list.append(b)
  }
  const provider = state.prefs.provider
    ? providers[state.prefs.provider]
    : 'Cualquier proveedor disponible'
  const doubleCheck = el(
    'div',
    'setting-row',
    el(
      'div',
      '',
      el('strong', '', 'Segunda opinión'),
      el(
        'p',
        '',
        'Otro agente revisa el borrador. Son dos llamadas que pueden usar proveedores distintos.',
      ),
    ),
    toggle('Segunda opinión', review, (on) => {
      review = on
    }),
  )
  body.append(
    list,
    el(
      'div',
      'field-grid',
      el('label', 'field', 'Prioridad', mode),
      el('label', 'field', 'Modelo', model),
    ),
    el('p', 'footnote', provider),
    doubleCheck,
  )
  dialog.append(
    el(
      'div',
      'dialog-actions',
      button(
        'Aplicar',
        () => {
          if (model.selectedOptions[0]?.disabled)
            return note('El modelo ya no está disponible. Elige otro o selecciona Automático.')
          dialog.close()
          save({ agent, model: model.value || null, review })
          if (strategy !== state.prefs.strategy) state.save({ strategy })
        },
        'primary',
        Check,
      ),
    ),
  )
  dialog.showModal()
  list.querySelector<HTMLButtonElement>('[aria-pressed=true]')?.focus()
}

export function attachDialog(
  pane: Pane | undefined,
  value: string,
  onSave: (s: string) => void,
  diagnose = false,
) {
  const { dialog, body } = modal(
    diagnose ? 'Preparar diagnóstico' : 'Adjuntar contexto',
    'attach-dialog',
  )
  const field = el('textarea', 'mono')
  field.setAttribute('aria-label', 'Texto que se enviará al modelo')
  field.placeholder = 'Pega la salida o el fragmento de código que quieras analizar.'
  field.spellcheck = false
  const count = el('span', 'footnote')
  const apply = button(
    diagnose ? 'Preparar' : 'Adjuntar',
    () => {
      if (!field.value.trim()) return
      dialog.close()
      onSave(field.value)
    },
    'primary',
    Paperclip,
  )
  function change() {
    const n = new TextEncoder().encode(field.value).length
    count.textContent = `${Math.ceil(n / 1024)} / 32 KiB`
    apply.disabled = !field.value.trim() || n > 32768
  }
  function fill(text: string) {
    field.value = limitUtf8(text, 32768)
    if (field.value !== text) note('Se muestran los primeros 32 KiB.')
    change()
    field.focus()
  }
  field.oninput = change
  const selected = pane?.term.getSelection() ?? ''
  const block = pane?.blocks[0]
  const last = block ? [block.command, block.output].join('\n') : ''
  const options = el('div', 'attach-sources')
  const sources = [
    ['Selección', selected],
    ['Último bloque', last],
    ['Pantalla visible', pane?.visibleText() ?? ''],
  ]
  for (const [label, text] of sources) {
    const b = button(label, () => fill(text), 'secondary', ChevronRight)
    b.disabled = !text
    options.append(b)
  }
  body.append(
    el('p', '', 'Revisa qué vas a compartir. Elimina las claves y los datos privados antes de enviar.'),
    options,
    field,
    el(
      'div',
      'dialog-actions',
      count,
      el('span', 'spacer'),
      button('Cancelar', () => dialog.close(), 'secondary'),
      apply,
    ),
  )
  dialog.showModal()
  fill(value || selected)
}
