import { t } from './i18n.ts'
import {
  allowedModels,
  providerChoices,
  switchProvider,
  type Choice,
  type Target,
} from './compare-logic.ts'
import { button, el, modal, select, toggle } from './dom.ts'
import { agents, modelName, providers, roles } from './meta.ts'
import type { State } from './state.ts'
import type { Provider } from './types.ts'

export type Picked = { target: Target; resume: boolean }

/** Chooses who takes a place in a comparison that has already started. */
export function pickSession(
  state: State,
  title: string,
  action: string,
  used: Choice[],
  initial: Choice,
  partial: boolean,
): Promise<Picked | undefined> {
  const models = allowedModels(state.data.models, state.prefs.provider)
  const choice = { ...initial }
  if (!models.some((m) => m.key === choice.model)) choice.model = models[0]?.key ?? ''
  let resume = false
  const { dialog, body } = modal(title, 'confirm')
  const fields = el('div', 'fields')
  const go = button(action, () => dialog.close('ok'), 'primary')
  const draw = () => {
    const provider = choice.model.split(':', 1)[0] as Provider
    fields.replaceChildren(
      el(
        'label',
        'field',
        t('Agente'),
        select(
          t('Agente'),
          agents.map((a) => [a, roles[a].name] as const),
          choice.agent,
          (value) => (choice.agent = value),
        ),
      ),
      el(
        'label',
        'field',
        t('Proveedor'),
        select(
          t('Proveedor'),
          providerChoices(models, state.prefs.provider, choice.model).map(
            (p) => [p, providers[p]] as const,
          ),
          provider,
          (value) => {
            choice.model = switchProvider(models, used, value, choice.agent)
            draw()
            fields.querySelector<HTMLSelectElement>(`[aria-label="${t('Proveedor')}"]`)?.focus()
          },
        ),
      ),
      el(
        'label',
        'field',
        t('Modelo'),
        select(
          t('Modelo'),
          models
            .filter((m) => m.provider === provider)
            .map((m) => [m.key, m.label ?? modelName(m.id)] as const),
          choice.model,
          (value) => (choice.model = value),
        ),
      ),
    )
  }
  draw()
  go.disabled = !models.length
  body.append(fields)
  if (partial)
    body.append(
      el(
        'div',
        'setting-row',
        el(
          'div',
          '',
          el('strong', '', t('Continuar lo recibido')),
          el('p', '', t('El modelo elegido completa el texto que quedó a medias.')),
        ),
        toggle(t('Continuar lo recibido'), false, (value) => (resume = value)),
      ),
    )
  body.append(
    el('p', '', t('Recibirá la misma tarea. Es una llamada y puede consumir cuota.')),
    el(
      'div',
      'dialog-actions',
      button(t('Cancelar'), () => dialog.close(), 'secondary'),
      go,
    ),
  )
  dialog.showModal()
  return new Promise((resolve) =>
    dialog.addEventListener(
      'close',
      () => {
        const model = models.find((m) => m.key === choice.model)
        resolve(
          dialog.returnValue === 'ok' && model
            ? { target: { agent: choice.agent, model }, resume }
            : undefined,
        )
      },
      { once: true },
    ),
  )
}
