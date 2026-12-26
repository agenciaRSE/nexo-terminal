import { t } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { ArrowLeft, ChevronRight, Code, Eye, Paperclip, Plus, Square } from 'lucide'
import { collectEvents } from './agent-stream.ts'
import { ComparisonArchive } from './compare-archive.ts'
import { ResultCard, type SavedCard, type View } from './compare-card.ts'
import { CompareForm } from './compare-form.ts'
import { CompareHistory } from './compare-history.ts'
import {
  allowedModels,
  LETTERS,
  lineChanges,
  projectPaths,
  suggest,
  type Brief,
  type Choice,
  type Target,
} from './compare-logic.ts'
import { devices, segmented, zoom } from './compare-preview.ts'
import { pickSession } from './compare-session.ts'
import { $, button, confirmDialog, el, heading, icon, note, select } from './dom.ts'
import { modelLabel, roles } from './meta.ts'
import type { State } from './state.ts'
import type { AgentEvent } from './types.ts'
import type { Workspace } from './workspace.ts'

type SessionEvent = { id: number; event: AgentEvent }
type Loaded = {
  path: string
  task: Brief & { created: number; favorite: number | null }
  versions: (SavedCard | null)[]
}
// The engine runs up to four calls at once, including the assistant.
const AT_ONCE = 4

export class Compare {
  private state: State
  private workspace: Workspace
  private form: CompareForm
  private page = el('div', 'page-body')
  private cards: ResultCard[] = []
  private brief?: Brief
  /** Comparison whose task is in the form. A saved one only gets there on request. */
  private drafted = ''
  private view: View = { mode: 'preview', path: '', device: 'desktop' }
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
  private history = new CompareHistory(
    (id) => this.load(id),
    () => (this.cards.length ? this.archive.id : ''),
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
    return !!this.running || this.archive.saving || this.unsaved
  }
  private get unsaved() {
    return this.cards.some((c) => c.status && !c.stored)
  }
  private open(path: string) {
    this.state.show('terminal')
    this.workspace.add(undefined, path)
  }
  private editTask() {
    if (this.brief && this.drafted !== this.archive.id) {
      this.form.fill(
        this.brief,
        this.choices.filter((c) => c.model),
      )
      this.drafted = this.archive.id
    }
    this.edit()
  }
  private edit() {
    const back = this.cards.length
      ? button(t('Ver resultados'), () => this.results(), 'secondary', ChevronRight)
      : undefined
    this.page.replaceChildren(
      heading(
        t('Comparar modelos'),
        t('Elige de dos a cuatro sesiones para que resuelvan la misma tarea por separado.'),
        back,
      ),
      this.form.root,
      this.history.root,
    )
    void this.history.refresh()
    $('#compare').scrollTop = 0
    if (this.state.page === 'compare') this.form.focus()
  }
  private async ask(title: string, detail: string, action: string) {
    if (this.checking) return false
    this.checking = true
    try {
      return await confirmDialog(title, detail, action)
    } finally {
      this.checking = false
    }
  }
  private available(targets: Target[]) {
    const models = allowedModels(this.state.data.models, this.state.prefs.provider)
    if (targets.every((t) => models.some((m) => m.key === t.model.key))) return true
    note(t('El modelo ya no está disponible. Revisa los proveedores y la selección.'))
    return false
  }
  private async start(brief: Brief, targets: Target[]) {
    if (this.running) return note(t('Espera a que termine la comparación en curso o detenla.'))
    if (this.archive.saving) return note(t('Espera a que termine el guardado.'))
    if (!this.available(targets)) return
    const disk = targets.filter((t) => t.model.key.startsWith('local:gguf/')).length
    const detail = [
      ...targets.map((t, i) => LETTERS[i] + ' · ' + roles[t.agent].name + ' · ' + modelLabel(t.model)),
      '',
      brief.context
        ? t('Se incluirá el contexto adjunto en cada envío.')
        : t('Se enviará la tarea sin el historial del chat.'),
      disk === targets.length
        ? t('Los archivos GGUF se procesarán en este equipo, uno cada vez.')
        : t(
            'Se harán {0} llamadas independientes. Cada proveedor puede consumir cuota.',
            targets.length,
          ),
      ...(disk > 1 && disk !== targets.length
        ? [t('Los archivos GGUF se cargarán de uno en uno.')]
        : []),
      ...(this.unsaved
        ? [t('Se perderán los resultados anteriores que no se han podido guardar.')]
        : []),
    ].join('\n')
    if (!(await this.ask(t('Confirmar comparación'), detail, t('Iniciar comparación')))) return
    this.brief = brief
    this.form.remember(brief.prompt)
    this.archive.start(brief)
    this.drafted = this.archive.id
    this.view = { ...this.view, mode: 'preview', path: '' }
    this.cards = targets.map((target, i) => this.card(i, target))
    this.results()
    await this.run(this.cards)
  }
  /** Adds one session to the open comparison, or takes the place of a failed one. */
  private async launch(slot: number, target: Target, partial = '') {
    if (!this.available([target])) return
    if (this.cards.filter((c) => !c.status).length >= AT_ONCE)
      return note(t('Nexo admite cuatro sesiones simultáneas. Espera a que termine una.'))
    const card = this.card(slot, target, partial)
    if (this.cards[slot]) this.cards[slot].root.replaceWith(card.root)
    else this.grid.append(card.root)
    this.cards[slot] = card
    this.update()
    await this.run([card], partial)
  }
  private async retry(slot: number, target: Target, partial: string) {
    const accepted = await this.ask(
      partial ? t('Continuar sesión') : t('Reintentar sesión'),
      t(
        '{0} · {1}\n{2} Es una llamada y puede consumir cuota.',
        LETTERS[slot],
        modelLabel(target.model),
        partial
          ? t('Recibirá la tarea y el texto que quedó a medias para completarlo.')
          : t('Empezará de nuevo con la misma tarea.'),
      ),
      partial ? t('Continuar') : t('Reintentar'),
    )
    if (accepted) await this.launch(slot, target, partial)
  }
  private get choices(): Choice[] {
    return this.cards.map((c) => ({ agent: c.target.agent, model: c.target.model.key }))
  }
  private async change(slot: number) {
    const card = this.cards[slot]
    const picked = await pickSession(
      this.state,
      t('Cambiar el modelo de {0}', card.letter),
      t('Iniciar'),
      this.choices,
      this.choices[slot],
      card.resumable,
    )
    if (picked && this.cards[slot] === card)
      await this.launch(slot, picked.target, picked.resume ? card.text : '')
  }
  private async add() {
    const models = allowedModels(this.state.data.models, this.state.prefs.provider)
    const picked = await pickSession(
      this.state,
      t('Añadir otro modelo'),
      t('Añadir'),
      this.choices,
      suggest(this.choices, models),
      false,
    )
    if (picked && this.brief && this.cards.length < LETTERS.length)
      await this.launch(this.cards.length, picked.target)
  }
  private async run(batch: ResultCard[], partial = '') {
    this.running++
    this.update()
    const pending = new Map(batch.map((card) => [card.id, card]))
    // The first launch goes as a group. Later ones join it one by one.
    const single = batch.length === 1
    try {
      await collectEvents<SessionEvent>(
        'compare',
        {
          comparison: {
            ...this.brief,
            provider: this.state.prefs.provider,
            sessions: batch.map(({ id, target }) => ({
              id,
              agent: target.agent,
              model: target.model.key,
            })),
            retry: single,
            partial: partial || null,
          },
          retrySlot: single ? batch[0].slot : null,
        },
        ({ id, event }) => {
          const card = pending.get(id)
          if (card && event.kind === 'end') {
            if (!card.status) card.fail(t('La sesión terminó sin entregar el resultado.'))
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
      if (!this.running && this.state.page !== 'compare') note(t('La comparación ha terminado.'))
    }
  }
  private handlers(slot: number, card: () => ResultCard) {
    return {
      finished: () => {
        // A card that comes from the disk is complete before it joins the page.
        if (this.cards[slot] !== card()) return
        this.state.dispatchEvent(new Event('usage'))
        this.update()
        void this.archive.save(card()).then(() => card().drawSaved())
      },
      retry: (partial: string) => this.retry(slot, card().target, partial),
      change: () => this.change(slot),
      zoom: () => zoom(this.cards, card(), this.view.path, this.view.device),
      select: (path: string) => this.render({ mode: 'code', path }),
      rated: () => this.state.dispatchEvent(new Event('usage')),
      favorite: () => {
        const chosen = !card().favorite
        this.cards.forEach((c) => c.mark(chosen && c === card()))
        void this.archive.mark(chosen ? slot : null)
      },
      saved: (page?: string) => invoke('open_saved', { id: this.archive.id, slot, page: page ?? null }),
      terminal: async () =>
        this.open(await invoke<string>('saved_folder', { id: this.archive.id, slot })),
    }
  }
  private card(slot: number, target: Target, partial = '') {
    const card: ResultCard = new ResultCard(
      slot,
      target,
      this.handlers(slot, () => card),
      partial,
    )
    return card
  }
  private async load(id: string) {
    if (this.running) return note(t('Espera a que termine la comparación en curso o detenla.'))
    if (this.archive.saving) return note(t('Espera a que termine el guardado.'))
    if (this.cards.length && this.archive.id === id) return this.results()
    if (
      this.unsaved &&
      !(await this.ask(
        t('Abrir comparación'),
        t('Hay resultados sin guardar y se perderán.'),
        t('Abrir'),
      ))
    )
      return
    const { path, task, versions } = await invoke<Loaded>('load_comparison', { id })
    const { prompt, context, shell, output, created, favorite } = task
    this.brief = { prompt, context, shell, output }
    this.archive.resume(id, path, this.brief, created, favorite)
    // A session that never ended leaves a gap. Later ones keep their letter.
    const last = versions.findLastIndex(Boolean)
    this.cards = versions.slice(0, last + 1).map((saved, slot) => {
      let card: ResultCard
      const actions = this.handlers(slot, () => card)
      if (saved) card = ResultCard.restore(slot, saved, { ...actions, finished: () => {} })
      else {
        const model = { provider: 'claude', id: 'default', key: '', tier: 'standard' } as const
        card = new ResultCard(slot, { agent: 'code', model }, { ...actions, finished: () => {} })
        card.fail(t('Esta sesión se cerró antes de terminar. Elige un modelo para repetirla.'))
        card.stored = true
      }
      card.mark(slot === favorite)
      card.drawSaved()
      return card
    })
    this.view = { ...this.view, mode: 'preview', path: '' }
    this.results()
  }
  private results() {
    const brief = this.brief!
    const task = el(
      'details',
      'compare-task',
      el('summary', '', el('span', 'ellipsis', brief.prompt), brief.context && icon(Paperclip, 15)),
      el('pre', '', brief.prompt),
    )
    if (brief.context) task.append(el('strong', '', t('Contexto adjunto')), el('pre', '', brief.context))
    const header = heading(
      brief.output === 'project' ? t('Comparar proyectos') : t('Comparar respuestas'),
      '',
      this.actions,
    )
    header.querySelector('p')!.replaceWith(this.progress)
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
        t(
          'Una raya indica que el proveedor no comunicó el dato. La vista previa ejecuta la página aislada de Nexo y de tus archivos.',
        ),
      ),
    )
    $('#compare').scrollTop = 0
    this.update()
  }
  private update() {
    const pending = this.cards.filter((c) => !c.status)
    const shown = this.cards.length
    this.grid.dataset.count = shown > 4 ? '3' : String(shown)
    const good = this.cards.filter((c) => c.status === 'ok').length
    const total = this.cards.length
    this.progress.textContent = pending.length
      ? t('{0} de {1} sesiones finalizadas', total - pending.length, total)
      : t('{0} de {1} sesiones completadas con éxito', good, total)
    this.actions.replaceChildren()
    if (pending.length)
      this.actions.append(
        button(
          t('Detener todas'),
          () => Promise.all(pending.map((c) => c.cancel())),
          'secondary',
          Square,
        ),
      )
    if (this.cards.length && this.cards.length < LETTERS.length)
      this.actions.append(button(t('Añadir otro modelo'), () => this.add(), 'secondary', Plus))
    if (!pending.length && !this.running)
      this.actions.append(
        button(t('Editar tarea'), () => this.editTask(), 'secondary', ArrowLeft),
        button(t('Nueva comparación'), () => this.reset(), 'secondary', Plus),
      )
    this.archive.draw()
    this.render({})
  }
  private async reset() {
    if (this.archive.saving) return note(t('Espera a que termine el guardado.'))
    if (
      !(await confirmDialog(
        t('Nueva comparación'),
        this.unsaved
          ? t('Hay resultados sin guardar y se perderán.')
          : t(
              'La comparación actual queda en Comparaciones guardadas. Se vaciará el cuadro de la tarea.',
            ),
        t('Empezar de nuevo'),
      ))
    )
      return
    this.cards = []
    this.archive.root.replaceChildren()
    this.files.replaceChildren()
    this.grid.replaceChildren()
    this.brief = undefined
    this.drafted = ''
    this.form.clear()
    this.edit()
  }
  private render(next: Partial<View>) {
    Object.assign(this.view, next)
    const pages = [...new Set(this.cards.flatMap((c) => c.pages))]
    const all = projectPaths(this.cards.map((c) => c.project))
    const preview = pages.length > 0 && this.view.mode === 'preview'
    const paths = preview ? (pages.length > 1 ? pages : []) : all
    if (!paths.includes(this.view.path)) this.view.path = ''
    this.files.hidden = !pages.length && !all.length
    const focused = this.files.contains(document.activeElement)
      ? document.activeElement?.closest('[aria-label]')?.getAttribute('aria-label')
      : undefined
    const label = preview ? t('Página') : t('Comparar archivo')
    const hint = el('small')
    this.files.replaceChildren(
      ...[
        pages.length > 0 &&
          segmented(
            t('Vista'),
            [
              ['preview', t('Vista previa'), Eye],
              ['code', t('Código'), Code],
            ] as const,
            this.view.mode,
            (mode) => this.render({ mode, path: '' }),
          ),
        preview &&
          segmented(t('Pantalla'), devices, this.view.device, (device) => this.render({ device })),
        paths.length > 0 &&
          el(
            'label',
            '',
            label,
            select(
              label,
              [['', preview ? t('Inicio') : t('Vista general')], ...paths.map((s) => [s, s] as const)],
              this.view.path,
              (path) => this.render({ path }),
            ),
          ),
        hint,
      ].filter((node) => node !== false),
    )
    if (focused) {
      const box = this.files.querySelector<HTMLElement>(`[aria-label="${focused}"]`)
      const target = box?.matches('select')
        ? box
        : box?.querySelector<HTMLElement>('[aria-pressed=true]')
      target?.focus({ preventScroll: true })
    }
    if (preview) {
      for (const card of this.cards) card.show({ ...this.view, mode: 'preview' })
      return
    }
    const visible = this.cards.flatMap((card) => {
      const file = card.project?.files.find((f) => f.path === this.view.path)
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
        ? t('Archivo grande. Se muestra sin resaltar.')
        : [...highlights.values()].some((s) => s.size)
          ? t('Se resaltan los cambios respecto a {0}.', first.card.letter)
          : t('El contenido coincide en las versiones que incluyen este archivo.')
    }
    for (const card of this.cards) card.show({ ...this.view, mode: 'code' }, highlights.get(card))
  }
}
