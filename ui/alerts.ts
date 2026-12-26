import { t } from './i18n.ts'
import { Bell, CircleAlert, CircleCheck, X } from 'lucide'
import { $, button, el, ib, icon } from './dom.ts'
import type { Signal } from './pane.ts'

const shown = new Map<number, HTMLElement>()

export function hideAlert(pane: number) {
  shown.get(pane)?.remove()
  shown.delete(pane)
}
// One card per session. A question stays until it is answered or dismissed.
export function showAlert(pane: number, kind: Signal, heading: string, title: string, open: () => void) {
  hideAlert(pane)
  const glyph = kind === 'error' ? CircleAlert : kind === 'done' ? CircleCheck : Bell
  const go = button('', open, 'alert-open')
  go.append(
    icon(glyph, 18),
    el('span', 'alert-text', el('strong', '', heading), el('span', 'ellipsis', title)),
  )
  const card = el(
    'div',
    'alert',
    go,
    ib(X, t('Descartar aviso'), () => hideAlert(pane)),
  )
  card.dataset.kind = kind
  card.role = kind === 'waiting' ? 'alert' : 'status'
  shown.set(pane, card)
  $('#alerts').prepend(card)
  // A newer card for the same session must keep its own time.
  if (kind !== 'waiting')
    window.setTimeout(() => {
      if (shown.get(pane) === card) hideAlert(pane)
    }, 8000)
}
