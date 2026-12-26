import { t } from './i18n.ts'
import { ChevronRight, Clipboard, FileCode2, Maximize2 } from 'lucide'
import { button, copy, el, ib, icon, modal } from './dom.ts'
import { answerBody } from './messages.ts'
import type { Project } from './types.ts'

function source(text: string, changes?: Set<number>) {
  const block = el('pre', 'compare-source')
  if (!text) return el('p', 'muted', t('Archivo vacío'))
  if (!changes?.size) block.textContent = text
  else {
    const lines = text.replaceAll('\r\n', '\n').split('\n')
    lines.forEach((line, i) => {
      const row = line + (i + 1 < lines.length ? '\n' : '')
      block.append(changes.has(i) ? el('mark', '', row) : row)
    })
  }
  return block
}

function tools(title: string, content: string, render: () => HTMLElement) {
  function expand() {
    const { dialog, body } = modal(title, 'compare-detail')
    body.append(
      render(),
      button(t('Copiar'), () => copy(content), 'secondary', Clipboard),
    )
    dialog.showModal()
  }
  return el(
    'div',
    'compare-tools',
    el('strong', 'ellipsis', title),
    ib(Maximize2, t('Ampliar {0}', title), expand),
    ib(Clipboard, t('Copiar {0}', title), () => copy(content)),
  )
}

export function projectBody(
  project: Project,
  path: string,
  select: (path: string) => void,
  changes?: Set<number>,
) {
  const box = el('div', 'compare-project')
  if (path) {
    const file = project.files.find((f) => f.path === path)
    if (!file) return el('p', 'compare-absent', t('Esta versión no incluye '), el('code', '', path), '.')
    const view = () => source(file.content, changes)
    box.append(tools(file.path, file.content, view), view())
    return box
  }
  if (project.summary) box.append(answerBody(project.summary))
  const list = el('div', 'compare-files')
  for (const file of project.files) {
    const fileButton = button(file.path, () => select(file.path), 'compare-file', FileCode2)
    fileButton.title = t('Comparar {0}', file.path)
    fileButton.append(icon(ChevronRight, 14))
    list.append(fileButton)
  }
  const n = project.files.length
  box.append(el('strong', 'compare-file-count', n + (n === 1 ? t(' archivo') : t(' archivos'))), list)
  return box
}

export function responseBody(text: string, ok: boolean) {
  const view = () => (ok ? answerBody(text) : el('pre', 'partial', text))
  return el(
    'div',
    'compare-response',
    tools(ok ? t('Respuesta') : t('Texto recibido'), text, view),
    view(),
  )
}
