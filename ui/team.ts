import { t, tr } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { ArrowRight, Check, FlaskConical, Route } from 'lucide'
import { $, button, el, heading, icon } from './dom.ts'
import { agents, modelLabel, roleIcon, roles, strategies, tiers } from './meta.ts'
import type { State } from './state.ts'
import type { Agent, Plan, Strategy, Tier } from './types.ts'

export function team(state: State, choose: (agent: Agent, text: string) => void) {
  const page = el('div', 'page-body')
  const list = el('div', 'agent-list')
  const controls = el('div', 'strategy-options')
  const field = el('textarea')
  field.placeholder = t('Ej. Revisa este diff de Rust y busca regresiones')
  field.rows = 3
  field.maxLength = 4096
  field.setAttribute('aria-label', t('Tarea de prueba'))
  const route = el('div', 'simulation')
  const deliver = button(
    t('Llevar al asistente'),
    () => {
      if (match) choose(match, field.value)
    },
    'secondary',
    ArrowRight,
  )
  let match: Agent | undefined
  let seq = 0
  let timer = 0
  function preview() {
    const id = ++seq
    clearTimeout(timer)
    deliver.disabled = true
    match = undefined
    if (!field.value.trim()) {
      route.replaceChildren(
        el(
          'div',
          'simulation-placeholder',
          icon(Route, 17),
          t('Escribe una tarea para ver la selección.'),
        ),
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
        const available = state.data.models.some(
          (m) => !m.unavailable && (!request.provider || m.provider === request.provider),
        )
        if (!available) {
          const rec = await invoke<{ agent: Agent; tier: Tier; reason: string }>(
            'offline_recommendation',
            { request },
          )
          if (id !== seq) return
          const row = el(
            'div',
            'route-step',
            roleIcon(rec.agent),
            el('strong', '', roles[rec.agent].name),
            icon(ArrowRight, 14),
            el('span', '', t('Perfil {0}', tiers[rec.tier].toLowerCase())),
          )
          route.replaceChildren(
            row,
            el(
              'small',
              '',
              t('{0}. Para obtener una respuesta necesitas un modelo disponible.', tr(rec.reason)),
            ),
            button(t('Ver proveedores'), () => state.show('settings'), 'mini', ArrowRight),
          )
          match = rec.agent
          deliver.disabled = false
          return
        }
        const result = await invoke<Plan>('preview', { request })
        if (id !== seq) return
        const step = result.steps[0]
        match = step.agent
        const row = el(
          'div',
          'route-step',
          roleIcon(step.agent),
          el('strong', '', roles[step.agent].name),
          icon(ArrowRight, 14),
          el('span', '', modelLabel(step.model)),
        )
        route.replaceChildren(row, el('small', '', tr(result.reason) + '. ' + tr(step.reason) + '.'))
        deliver.disabled = false
      } catch (e) {
        if (id === seq) route.replaceChildren(el('p', 'warn', tr(e)))
      }
    }, 125)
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
  route.setAttribute('role', 'status')
  drawStrategies()
  preview()
  const demo = el(
    'section',
    'lab',
    el('div', 'panel-title', el('h2', '', icon(FlaskConical, 17), t('Probar asignación'))),
    el('p', '', t('Esta prueba se realiza en el equipo y no consume tokens.')),
    field,
    route,
    deliver,
  )
  page.append(
    heading(
      t('Agentes'),
      t('Elige la prioridad de las respuestas o abre una tarea con un especialista.'),
    ),
    controls,
    el('div', 'team-columns', el('div', '', el('h2', '', t('Especialistas')), list), demo),
    el(
      'p',
      'footnote',
      t(
        'Nexo compara la tarea con la capacidad estimada de los modelos. A partir de cinco llamadas por agente y modelo en 30 días tiene en cuenta los errores y la duración. Con tres valoraciones también usa tus votos.',
      ),
    ),
  )
  $('#agents').replaceChildren(page)
}
