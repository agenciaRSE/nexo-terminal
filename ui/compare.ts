import { ArrowLeft, ChevronRight, Paperclip, Plus, Square } from 'lucide'
import { collectEvents } from './agent-stream.ts'
import { ComparisonArchive } from './compare-archive.ts'
import { ResultCard } from './compare-card.ts'
import { CompareForm } from './compare-form.ts'
import { allowedModels, lineChanges, projectPaths, type Brief, type Target } from './compare-logic.ts'
import { $, button, confirmDialog, el, heading, icon, note, select } from './dom.ts'
import { modelLabel, roles } from './meta.ts'
import type { State } from './state.ts'
import type { AgentEvent } from './types.ts'
import type { Workspace } from './workspace.ts'

type SessionEvent = { id: number; event: AgentEvent }

export class Compare {
  private state: State
  private workspace: Workspace
  private form: CompareForm
  private page = el('div', 'page-body')
  private cards: ResultCard[] = []
  private brief?: Brief
  private path = ''
  private files = el('div', 'compare-paths')
  private grid = el('div', 'compare-grid')
  private actions = el('div', 'row-actions')
  private progress = el('p')
  private checking = false
  private running = 0
  private archive = new ComparisonArchive(
    () => this.cards,
    (path) => this.open(path),
  )

  constructor(state: State, workspace: Workspace) {
    this.state = state
    this.workspace = workspace
    this.form = new CompareForm(state, workspace, (brief, targets) => this.start(brief, targets))
    $('#compare').append(this.page)
    this.progress.setAttribute('role', 'status')
    state.addEventListener('cleared', () =>
      this.grid.querySelectorAll('.rating').forEach((el) => el.remove()),
    )
    this.edit()
  }
  show() {
    if (this.form.root.isConnected) this.form.focus()
  }
  get needsConfirm() {
    return (
      !!this.running ||
      this.saving ||
      (!this.archive.saved && this.cards.some((c) => c.status === 'ok' && !c.saved))
    )
  }
  private get saving() {
    return this.archive.saving || this.cards.some((card) => card.saving)
  }
  private open(path: string) {
    this.state.show('terminal')
    this.workspace.add(undefined, path)
  }
  private edit() {
    const back = this.cards.length
      ? button('Ver resultados', () => this.results(), 'secondary', ChevronRight)
      : undefined
    this.page.replaceChildren(
      heading(
        'Comparar modelos',
        'Elige de dos a cuatro sesiones para que resuelvan la misma tarea por separado.',
        back,
      ),
      this.form.root,
    )
    $('#compare').scrollTop = 0
    if (this.state.page === 'compare') this.form.focus()
  }
  private async start(brief: Brief, targets: Target[], retry?: number) {
    if (this.checking || (retry === undefined && this.running)) return
    if (this.saving) return note('Espera a que termine el guardado.')
    const provider = this.state.prefs.provider
    const available = allowedModels(this.state.data.models, provider)
    if (targets.some((t) => !available.some((m) => m.key === t.model.key))) {
      note('El modelo ya no está disponible. Revisa los proveedores y la selección.')
      return
    }
    const disk = targets.filter((t) => t.model.key.startsWith('local:gguf/')).length
    const detail = [
      ...targets.map(
        (t, i) => 'ABCD'[retry ?? i] + ' · ' + roles[t.agent].name + ' · ' + modelLabel(t.model),
      ),
      '',
      brief.context
        ? 'Se incluirá el contexto adjunto en cada envío.'
        : 'Se enviará la tarea sin el historial del chat.',
      disk === targets.length
        ? 'Los archivos GGUF se procesarán en este equipo, uno cada vez.'
        : retry !== undefined
          ? 'Solo se repetirá esta llamada. Puede consumir cuota.'
          : 'Se harán ' +
            targets.length +
            ' llamadas independientes. Cada proveedor puede consumir cuota.',
      ...(disk > 1 && disk !== targets.length ? ['Los archivos GGUF se cargarán de uno en uno.'] : []),
      ...(retry === undefined && this.cards.length ? ['Se sustituirán los resultados anteriores.'] : []),
    ].join('\n')
    this.checking = true
    try {
      if (
        !(await confirmDialog(
          retry !== undefined ? 'Reintentar sesión' : 'Confirmar comparación',
          detail,
          retry !== undefined ? 'Reintentar' : 'Iniciar comparación',
        ))
      )
        return
    } finally {
      this.checking = false
    }
    this.brief = brief
    if (retry === undefined) this.form.remember(brief.prompt)
    this.archive.reset()
    this.running++
    const batch = targets.map((target, i) => this.card(retry ?? i, target))
    if (retry !== undefined) {
      this.cards[retry].root.replaceWith(batch[0].root)
      this.cards[retry] = batch[0]
      this.update()
    } else {
      this.path = ''
      this.cards = batch
      this.results()
    }
    const sessions = batch.map(({ id, target }) => ({
      id,
      agent: target.agent,
      model: target.model.key,
    }))
    const pending = new Map(batch.map((card) => [card.id, card]))
    try {
      await collectEvents<SessionEvent>(
        'compare',
        {
          comparison: { ...brief, provider, sessions, retry: retry !== undefined },
          retrySlot: retry ?? null,
        },
        ({ id, event }) => {
          const card = pending.get(id)
          if (card && event.kind === 'end') {
            if (!card.status) card.fail('La sesión terminó sin entregar el resultado.')
            pending.delete(id)
          } else card?.receive(event)
          return !pending.size
        },
      )
    } catch (e) {
      for (const card of pending.values()) card.fail(String(e))
    } finally {
      this.running--
      this.update()
      if (!this.running && this.state.page !== 'compare') note('La comparación ha terminado.')
    }
  }
  private card(index: number, target: Target) {
    return new ResultCard('ABCD'[index], target, {
      changed: () => {
        this.state.dispatchEvent(new Event('usage'))
        this.update()
      },
      retry: () => this.start(this.brief!, [target], index),
      select: (path) => this.selectFile(path),
      rated: () => this.state.dispatchEvent(new Event('usage')),
      favorite: () => {
        if (this.archive.saving) return
        this.cards.forEach((card, i) => card.mark(i === index && !card.favorite))
        if (this.archive.saved) this.archive.reset()
      },
      open: (path) => this.open(path),
    })
  }
  private results() {
    const brief = this.brief!
    const task = el(
      'details',
      'compare-task',
      el('summary', '', el('span', 'ellipsis', brief.prompt), brief.context && icon(Paperclip, 15)),
      el('pre', '', brief.prompt),
    )
    if (brief.context) task.append(el('strong', '', 'Contexto adjunto'), el('pre', '', brief.context))
    const header = heading(
      brief.output === 'project' ? 'Comparar proyectos' : 'Comparar respuestas',
      '',
      this.actions,
    )
    header.querySelector('p')!.replaceWith(this.progress)
    this.grid.dataset.count = String(this.cards.length)
    this.grid.replaceChildren(...this.cards.map((card) => card.root))
    this.page.replaceChildren(
      header,
      task,
      this.files,
      this.grid,
      this.archive.root,
      el(
        'p',
        'footnote',
        'Los resultados se conservan en esta ventana. Una raya indica que el proveedor no comunicó el dato.',
      ),
    )
    $('#compare').scrollTop = 0
    this.update()
  }
  private update() {
    const pending = this.cards.filter((c) => !c.status)
    const good = this.cards.filter((c) => c.status === 'ok').length
    const total = this.cards.length
    this.progress.textContent = pending.length
      ? total - pending.length + ' de ' + total + ' sesiones finalizadas'
      : good + ' de ' + total + ' sesiones completadas con éxito'
    this.actions.replaceChildren()
    if (pending.length)
      this.actions.append(
        button('Detener todas', () => Promise.all(pending.map((c) => c.cancel())), 'secondary', Square),
      )
    else if (!this.running)
      this.actions.append(
        button('Editar tarea', () => this.edit(), 'secondary', ArrowLeft),
        button('Nueva comparación', () => this.reset(), 'secondary', Plus),
      )
    this.archive.root.hidden = !!this.running || !good
    this.selectFile(this.path)
  }
  private async reset() {
    if (this.saving) return note('Espera a que termine el guardado.')
    if (
      !(await confirmDialog(
        'Nueva comparación',
        'Se descartarán la tarea y los resultados de esta ventana. Los proyectos guardados y las métricas se conservarán.',
        'Empezar de nuevo',
      ))
    )
      return
    this.cards = []
    this.archive.root.replaceChildren()
    this.files.replaceChildren()
    this.grid.replaceChildren()
    this.brief = undefined
    this.form.clear()
    this.edit()
  }
  private selectFile(path: string) {
    const paths = projectPaths(this.cards.map((c) => c.project))
    this.path = paths.includes(path) ? path : ''
    this.files.hidden = !paths.length
    if (!paths.length) return
    const wasFocused = this.files.contains(document.activeElement)
    const selector = select(
      'Comparar archivo',
      [['', 'Vista general'], ...paths.map((s) => [s, s] as const)],
      this.path,
      (s) => {
        this.selectFile(s)
        this.files.querySelector('select')?.focus({ preventScroll: true })
      },
    )
    const hint = el('small')
    this.files.replaceChildren(el('label', '', 'Comparar archivo', selector), hint)
    if (wasFocused) selector.focus({ preventScroll: true })
    const visible = this.cards.flatMap((card) => {
      const file = card.project?.files.find((f) => f.path === this.path)
      return file ? [{ card, file }] : []
    })
    const highlights = new Map<ResultCard, Set<number>>()
    if (visible.length > 1) {
      const first = visible[0]
      const base = new Set<number>()
      highlights.set(first.card, base)
      for (const other of visible.slice(1)) {
        const diff = lineChanges(first.file.content, other.file.content)
        if (!diff) {
          highlights.clear()
          break
        }
        diff[0].forEach((n) => base.add(n))
        highlights.set(other.card, diff[1])
      }
      hint.textContent = !highlights.size
        ? 'Archivo grande. Se muestra sin resaltar.'
        : [...highlights.values()].some((s) => s.size)
          ? 'Se resaltan los cambios respecto a ' + first.card.letter + '.'
          : 'El contenido coincide en las versiones que incluyen este archivo.'
    }
    for (const card of this.cards) card.showFile(this.path, highlights.get(card))
  }
}
