import { t, tr } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import {
  Check,
  Clipboard,
  CornerDownLeft,
  LoaderCircle,
  TriangleAlert,
  ThumbsUp,
  ThumbsDown,
} from 'lucide'
import { button, copy, el, ib, icon } from './dom.ts'
import { formatTime, formatTokens, parseAnswer, safeCommand } from './logic.ts'
import { modelLabel, modelName, roleIcon, roles, statusLabel } from './meta.ts'
import type { Agent, AgentEvent, Step } from './types.ts'

function prose(text: string) {
  const area = el('div', 'prose')
  for (const s of text.split('\n')) {
    const line = el('div', 'prose-line')
    if (!s.trim()) {
      line.classList.add('break')
      area.append(line)
      continue
    }
    if (/^#{1,4} /.test(s)) line.classList.add('prose-title')
    const value = s.replace(/^#{1,4} /, '').replace(/^[-*] /, '• ')
    for (const word of value.split(/(`[^`\n]{1,2048}`|\*\*[^*\n]{1,2048}\*\*)/g)) {
      if (word.startsWith('`') && word.endsWith('`')) line.append(el('code', '', word.slice(1, -1)))
      else if (word.startsWith('**') && word.endsWith('**'))
        line.append(el('strong', '', word.slice(2, -2)))
      else line.append(word)
    }
    area.append(line)
  }
  return area
}

export function answerBody(text: string, insert?: (s: string) => void) {
  const box = el('div', 'answer')
  for (const block of parseAnswer(text)) {
    if (block.kind === 'text') {
      box.append(prose(block.text))
      continue
    }
    const tools = el(
      'div',
      'code-tools',
      el('span', 'mono', block.lang || t('Código')),
      el('span', 'spacer'),
      ib(Clipboard, t('Copiar código'), () => copy(block.text)),
    )
    if (
      insert &&
      safeCommand(block.text) &&
      /^(powershell|ps1?|pwsh|cmd|bash|console|shell|bat|sh|zsh)?$/i.test(block.lang ?? '')
    ) {
      tools.append(
        button(
          t('Insertar'),
          () => insert(block.text),
          'mini',
          CornerDownLeft,
          t('Insertar sin ejecutar'),
        ),
      )
    }
    box.append(el('div', 'code-block', tools, el('pre', '', el('code', '', block.text))))
  }
  return box
}

export function rating(task: number, agent: Agent, onChange: () => void) {
  let selected: boolean | null = null
  const up = ib(ThumbsUp, t('Respuesta útil'), () => change(true))
  const down = ib(ThumbsDown, t('Respuesta poco útil'), () => change(false))
  const box = el('div', 'rating', up, down)
  const render = () => {
    up.setAttribute('aria-pressed', String(selected === true))
    down.setAttribute('aria-pressed', String(selected === false))
  }
  async function change(yes: boolean) {
    up.disabled = down.disabled = true
    const value = selected === yes ? null : yes
    try {
      await invoke('rate_response', { task, agent, value })
      selected = value
      render()
      onChange()
    } finally {
      up.disabled = down.disabled = false
    }
  }
  render()
  return box
}

export class Message {
  root: HTMLElement
  text = ''
  private content = el('div', 'message-content')
  private meta = el('div', 'message-meta')
  private label: HTMLElement
  private requested: string
  private partial = el('div', 'partial')
  private refresh = 0
  private agent: Agent
  private render: () => void
  private insert: (s: string) => void
  constructor(step: Step, render: () => void, insert: (s: string) => void, review: boolean) {
    this.agent = step.agent
    this.render = render
    this.insert = insert
    this.requested = step.model.id
    this.label = el('span', 'muted ellipsis', modelLabel(step.model))
    this.label.title = modelLabel(step.model)
    const head = el(
      'div',
      'message-head',
      roleIcon(step.agent),
      el('strong', '', roles[step.agent].name),
      this.label,
    )
    this.meta.append(
      icon(LoaderCircle, 14),
      el('span', '', review ? t('Contrastando el borrador…') : t('Preparando respuesta…')),
    )
    this.root = el('article', 'message working', head, this.content, this.meta)
    this.content.append(this.partial)
  }
  progress(text: string) {
    this.meta.replaceChildren(icon(LoaderCircle, 14), el('span', '', text))
  }
  append(delta: string) {
    if (!this.text) this.progress(t('Respondiendo…'))
    this.text += delta
    if (!this.refresh)
      this.refresh = requestAnimationFrame(() => {
        this.refresh = 0
        this.partial.textContent = this.text
        this.render()
      })
  }
  finish(e: Extract<AgentEvent, { kind: 'finish' }>, changed: () => void) {
    cancelAnimationFrame(this.refresh)
    this.root.classList.remove('working')
    if (e.model !== this.requested) this.label.textContent = modelName(e.model)
    const good = e.status === 'ok'
    this.content.replaceChildren(
      good ? answerBody(this.text, this.insert) : el('div', 'partial', this.text),
    )
    if (e.error) this.content.append(el('div', 'inline-error', icon(TriangleAlert, 16), tr(e.error)))
    const state = el('span', good ? 'good' : 'muted', statusLabel[e.status])
    this.meta.replaceChildren(
      good ? icon(Check, 14) : icon(TriangleAlert, 14),
      state,
      el('span', '', formatTime(e.duration)),
    )
    if (e.usage.input !== null && e.usage.output !== null)
      this.meta.append(el('span', '', formatTokens(e.usage.input + e.usage.output) + ' tokens'))
    const actions = el('div', 'response-tools')
    if (good && e.task !== null) actions.append(rating(e.task, this.agent, changed))
    if (this.text) actions.append(ib(Clipboard, t('Copiar respuesta'), () => copy(this.text)))
    this.meta.append(actions)
    this.render()
  }
}
