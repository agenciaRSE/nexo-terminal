import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, Check, FlaskConical, Route } from 'lucide'
import { $, button, el, heading, icon } from './dom.ts'
import { agents, modelLabel, roleIcon, roles, strategies } from './meta.ts'
import type { State } from './state.ts'
import type { Agent, Plan, Strategy } from './types.ts'

export function team(state: State, choose: (agent: Agent, text: string) => void) {
  const page = el('div', 'page-body')
  const list = el('div', 'agent-list')
  const controls = el('div', 'strategy-options')
  const field = el('textarea')
  field.placeholder = 'Ej. Revisa este diff de Rust y busca regresiones'
  field.rows = 3
  field.maxLength = 4096
  field.setAttribute('aria-label', 'Tarea de prueba')
  const route = el('div', 'simulation')
  const deliver = button(
    'Llevar al asistente',
    () => {
      if (plan) choose(plan.steps[0].agent, field.value)
    },
    'secondary',
    ArrowRight,
  )
  let plan: Plan | undefined
  let seq = 0
  let timer = 0
  function preview() {
    const id = ++seq
    clearTimeout(timer)
    deliver.disabled = true
    if (!field.value.trim()) {
      route.replaceChildren(
        el('div', 'simulation-placeholder', icon(Route, 17), 'Escribe una tarea para ver la selección.'),
      )
      return
    }
    const request = {
      prompt: field.value,
      provider: state.prefs.provider,
      strategy: state.prefs.strategy,
    }
    timer = window.setTimeout(async () => {
      try {
        const result = await invoke<Plan>('preview', { request })
        if (id !== seq) return
        plan = result
        const step = result.steps[0]
        const row = el(
          'div',
          'route-step',
          roleIcon(step.agent),
          el('strong', '', roles[step.agent].name),
          icon(ArrowRight, 14),
          el('span', '', modelLabel(step.model)),
        )
        route.replaceChildren(row, el('small', '', result.reason + '. ' + step.reason + '.'))
        deliver.disabled = false
      } catch (e) {
        if (id === seq) route.replaceChildren(el('p', 'warn', String(e)))
      }
    }, 120)
  }
  function drawStrategies() {
    controls.replaceChildren(
      ...(['fast', 'balanced', 'quality'] as Strategy[]).map((key) => {
        const s = strategies[key]
        const b = button(
          '',
          () => {
            state.save({ strategy: key })
            drawStrategies()
            preview()
          },
          'strategy',
        )
        b.append(
          icon(s.glyph, 19),
          el('div', '', el('strong', '', s.label), el('small', '', s.detail)),
          icon(Check, 16),
        )
        b.setAttribute('aria-pressed', String(state.prefs.strategy === key))
        return b
      }),
    )
  }
  for (const role of agents) {
    const r = roles[role]
    const b = button('', () => choose(role, r.example), 'agent-row')
    b.append(
      roleIcon(role, true),
      el('div', '', el('strong', '', r.name), el('small', '', r.detail)),
      icon(ArrowRight, 17),
    )
    list.append(b)
  }
  field.oninput = preview
  drawStrategies()
  preview()
  const demo = el(
    'section',
    'lab',
    el('div', 'panel-title', el('h2', '', icon(FlaskConical, 17), 'Probar asignación')),
    el('p', '', 'Esta prueba se realiza en el equipo y no consume tokens.'),
    field,
    route,
    deliver,
  )
  page.append(
    heading('Agentes', 'Elige la prioridad de las respuestas o abre una tarea con un especialista.'),
    controls,
    el('div', 'team-columns', el('div', '', el('h2', '', 'Especialistas'), list), demo),
    el(
      'p',
      'footnote',
      'Nexo compara la tarea con la capacidad estimada de los modelos. A partir de cinco llamadas por agente y modelo en 30 días tiene en cuenta los errores y la duración. Con tres valoraciones también usa tus votos.',
    ),
  )
  $('#agents').replaceChildren(page)
}
