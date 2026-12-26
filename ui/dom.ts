import { t, tr } from './i18n.ts'
import { createElement, type IconNode, X, Check } from 'lucide'
export type Child = Node | string | false | null | undefined
export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  cls = '',
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag)
  if (cls) node.className = cls
  for (const item of children) if (typeof item === 'string' || item instanceof Node) node.append(item)
  return node
}
export function $(selector: string) {
  const node = document.querySelector<HTMLElement>(selector)
  if (!node) throw new Error('Falta el elemento ' + selector)
  return node
}
export function icon(shape: IconNode, size = 17) {
  return createElement(shape, {
    width: size,
    height: size,
    'aria-hidden': 'true',
    'stroke-width': 1.75,
    focusable: 'false',
  })
}
export function button(text: string, action: () => unknown, cls = '', glyph?: IconNode, tip?: string) {
  const b = el('button', cls, glyph && icon(glyph), text && el('span', '', text))
  b.type = 'button'
  if (tip) {
    b.title = tip
    if (!text) b.setAttribute('aria-label', tip)
  }
  b.addEventListener('click', () => {
    try {
      const result = action()
      if (result instanceof Promise) result.catch(note)
    } catch (e) {
      note(e)
    }
  })
  return b
}
export function ib(glyph: IconNode, label: string, action: () => unknown, cls = '') {
  return button('', action, 'ico ' + cls, glyph, label)
}
export function keycap(text: string) {
  return el('kbd', '', text)
}
export function select<T extends string>(
  label: string,
  options: readonly (readonly [T, string])[],
  current: T,
  onChange: (v: T) => unknown,
) {
  const control = el('select')
  control.setAttribute('aria-label', label)
  control.title = label
  for (const [value, text] of options) {
    const option = el('option', '', text)
    option.value = value
    control.append(option)
  }
  control.value = current
  control.onchange = () => {
    onChange(control.value as T)
  }
  return control
}
export function toggle(label: string, on: boolean, change: (value: boolean) => unknown) {
  const b = button(
    '',
    () => {
      on = !on
      b.setAttribute('aria-checked', String(on))
      change(on)
    },
    'switch',
  )
  b.role = 'switch'
  b.setAttribute('aria-label', label)
  b.setAttribute('aria-checked', String(on))
  b.append(el('span', 'thumb'))
  return b
}
let timeout = 0
export function note(message: unknown) {
  const area = $('#toast')
  area.textContent = tr(message)
  area.hidden = false
  window.clearTimeout(timeout)
  timeout = window.setTimeout(() => (area.hidden = true), 4400)
}
export async function copy(text: string) {
  await navigator.clipboard.writeText(text)
  note(t('Copiado al portapapeles'))
}
export function modal(title: string, cls = '') {
  const dialog = el('dialog', cls)
  dialog.setAttribute('aria-label', title)
  const head = el(
    'div',
    'dialog-head',
    el('h2', '', title),
    ib(X, t('Cerrar'), () => dialog.close()),
  )
  const body = el('div', 'dialog-body')
  dialog.append(head, body)
  document.body.append(dialog)
  dialog.onclose = () => dialog.remove()
  dialog.addEventListener('click', (e) => {
    if (e.target !== dialog) return
    const box = dialog.getBoundingClientRect()
    if (e.clientX < box.left || e.clientX > box.right || e.clientY < box.top || e.clientY > box.bottom)
      dialog.close()
  })
  return { dialog, body }
}
/** Tells that a location is slow, and later that it does not answer. The window
 * stays usable, and the answer still counts if it arrives. */
export async function waiting<T>(answer: Promise<T>, tell: (message: string, failed: boolean) => void) {
  const soon = window.setTimeout(() => tell(t('Esperando a esa ubicación…'), false), 700)
  const late = window.setTimeout(
    () => tell(t('Error: esa ubicación no responde. Puedes elegir otra o cancelar.'), true),
    6000,
  )
  try {
    return await answer
  } finally {
    window.clearTimeout(soon)
    window.clearTimeout(late)
  }
}
export function confirmDialog(
  title: string,
  description: string,
  action: string,
  raw?: string,
  danger = false,
  initial: 'cancel' | 'action' = 'cancel',
): Promise<boolean> {
  const { dialog, body } = modal(title, 'confirm')
  body.append(el('p', '', description))
  if (raw) body.append(el('pre', 'preview-text', raw))
  const cancel = button(t('Cancelar'), () => dialog.close(), 'secondary')
  const go = button(
    action,
    () => dialog.close('ok'),
    danger ? 'danger' : 'primary',
    danger ? undefined : Check,
  )
  const actions = el('div', 'dialog-actions', cancel, go)
  actions.addEventListener('keydown', (event) => {
    if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(event.key)) {
      event.preventDefault()
      if (!event.repeat) (event.target === go ? cancel : go).focus()
    }
  })
  const first = initial === 'action' ? go : cancel
  first.autofocus = true
  body.append(actions)
  dialog.showModal()
  return new Promise((resolve) =>
    dialog.addEventListener('close', () => resolve(dialog.returnValue === 'ok'), { once: true }),
  )
}
export function empty(title: string, detail: string, glyph: IconNode, ...children: Child[]) {
  return el('div', 'empty', icon(glyph, 28), el('h3', '', title), el('p', '', detail), ...children)
}
export function heading(title: string, subtitle: string, actions?: HTMLElement) {
  return el('div', 'page-heading', el('div', '', el('h1', '', title), el('p', '', subtitle)), actions)
}
export function row(title: string, description: string, control: HTMLElement) {
  return el(
    'div',
    'setting-row',
    el('div', '', el('strong', '', title), el('p', '', description)),
    control,
  )
}
