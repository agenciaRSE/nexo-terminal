import { t } from './i18n.ts'
import { parseAnswer } from './logic.ts'
import {
  providers,
  type Agent,
  type Model,
  type Project,
  type ProjectFile,
  type Provider,
} from './types.ts'

// The order matches the folders and hosts in src/library.rs and src/preview.rs.
export const LETTERS = 'ABCDEFGH'

export type Choice = { agent: Agent; model: string }
export type Target = { agent: Agent; model: Model }
export type Brief = {
  prompt: string
  context: string
  shell: string
  output: 'project' | 'answer'
}

export function allowedModels(models: Model[], provider: Provider | null) {
  return models.filter((m) => !m.unavailable && (!provider || m.provider === provider))
}

// Keep a vanished selection visible until the user chooses another target.
export function providerChoices(models: Model[], filter: Provider | null, key: string): Provider[] {
  if (filter) return [filter]
  const choices = [...new Set(models.map((m) => m.provider))]
  const previous = key.split(':', 1)[0] as Provider
  if (Object.hasOwn(providers, previous) && !choices.includes(previous)) choices.unshift(previous)
  return choices
}

export function switchProvider(models: Model[], others: Choice[], provider: Provider, agent: Agent) {
  const available = allowedModels(models, provider)
  const fresh = available.find((m) => !others.some((c) => c.model === m.key && c.agent === agent))
  return (fresh ?? available[0] ?? models.find((m) => m.provider === provider))?.key ?? ''
}

// Prefer a second provider, then another model, then another role on the same model.
export function suggest(choices: Choice[], models: Model[]): Choice {
  models = allowedModels(models, null)
  const used = choices.map((c) => c.model)
  const providers = new Set(models.filter((m) => used.includes(m.key)).map((m) => m.provider))
  const fresh = models.filter((m) => !used.includes(m.key))
  const distinct = fresh.filter((m) => !providers.has(m.provider))
  const candidates = distinct.length ? distinct : fresh
  const next = candidates.find((m) => m.tier === 'standard') ?? candidates[0]
  if (next) return { agent: 'code', model: next.key }
  for (const agent of ['code', 'plan', 'review', 'debug', 'shell'] as const) {
    const model = models.find((m) => !choices.some((c) => c.agent === agent && c.model === m.key))
    if (model) return { agent, model: model.key }
  }
  return { agent: 'code', model: '' }
}

/** Sessions of a saved comparison that fit the form: up to four, none repeated. */
export function formChoices(choices: Choice[], provider: Provider | null): Choice[] {
  return choices
    .filter((c) => !provider || c.model.startsWith(provider + ':'))
    .filter((c, i, all) => all.findIndex((o) => o.agent === c.agent && o.model === c.model) === i)
    .slice(0, 4)
    .map((c) => ({ ...c }))
}

export function validateComparison(choices: Choice[], models: Model[], prompt: string) {
  if (choices.length < 2 || choices.length > 4) return t('Elige entre dos y cuatro sesiones.')
  if (choices.some((c) => !models.some((m) => !m.unavailable && m.key === c.model)))
    return t('Hay un modelo que ya no está disponible. Elige otro antes de comparar.')
  if (
    choices.some((c, i) => choices.slice(0, i).some((o) => o.agent === c.agent && o.model === c.model))
  )
    return t('Cambia el agente o el modelo de una de las sesiones repetidas.')
  if (new TextEncoder().encode(prompt).length > 16384)
    return t('La tarea supera los 16 KiB. Acorta el texto.')
  return ''
}

/** A sortable folder name. The random tail separates two launches in the same second. */
export function comparisonId(prompt: string, now: Date) {
  const two = (n: number) => String(n).padStart(2, '0')
  const day = [now.getFullYear(), two(now.getMonth() + 1), two(now.getDate())].join('-')
  const time = two(now.getHours()) + two(now.getMinutes()) + two(now.getSeconds())
  const words = prompt
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .slice(0, 36)
    .replace(/^-|-$/g, '')
  const tail = Math.random().toString(36).slice(2, 6).padEnd(4, '0')
  return [day, time, words, tail].filter(Boolean).join('-')
}

/** Files that can be shown from an answer without a valid project, even if it was cut. */
export function answerFiles(text: string): ProjectFile[] {
  const marked = [
    ...text.matchAll(/^<<<NEXO_FILE:? (.+?)>>>[ \t]*\r?\n([\s\S]*?)(?=^<<<NEXO_|(?![\s\S]))/gm),
  ]
  if (marked.length) return marked.map((m) => ({ path: m[1], content: m[2] }))
  const whole = text.trim()
  if (/^(<!doctype html|<html)/i.test(whole)) return [{ path: 'index.html', content: whole }]
  if (/^<svg[\s>]/i.test(whole)) return [{ path: 'imagen.svg', content: whole }]
  const blocks = parseAnswer(text).filter((b) => b.kind === 'code')
  const of = (...langs: string[]) => blocks.filter((b) => langs.includes(b.lang!.toLowerCase()))
  const html = of('html').sort((a, b) => b.text.length - a.text.length)[0]
  if (!html)
    return of('svg', 'xml')
      .filter((b) => /<svg[\s>]/i.test(b.text))
      .map((b, i) => ({ path: `imagen-${i + 1}.svg`, content: b.text }))
  const files = [{ path: 'index.html', content: html.text }]
  // Give the separate blocks the names that the page asks for, in order.
  for (const [pattern, found] of [
    [/<link[^>]+href=["'](?:\.\/)?([\w./-]+\.css)["']/gi, of('css')],
    [/<script[^>]+src=["'](?:\.\/)?([\w./-]+\.m?js)["']/gi, of('js', 'javascript')],
  ] as const) {
    const names = [...html.text.matchAll(pattern)].map((m) => m[1])
    found.slice(0, names.length).forEach((b, i) => files.push({ path: names[i], content: b.text }))
  }
  return files
}

/** Pages that open without a build step, the entry first. Drawings if there are none. */
export function previewPages(files: ProjectFile[]) {
  const source = /<script[^>]+src=["'][^"']+\.(?:tsx?|jsx|vue|svelte)["']/i
  const rank = (path: string) => path.split('/').length * 2 - Number(/(^|\/)index\.html?$/i.test(path))
  const pages = files.filter((f) => /\.html?$/i.test(f.path) && !source.test(f.content))
  return (pages.length ? pages : files.filter((f) => /\.svg$/i.test(f.path)))
    .map((f) => f.path)
    .sort((a, b) => rank(a) - rank(b) || a.localeCompare(b, 'es'))
}

export function projectPaths(projects: (Project | undefined)[]) {
  const paths = new Set(projects.flatMap((p) => p?.files.map((f) => f.path) ?? []))
  return [...paths].sort((a, b) => a.localeCompare(b, 'es'))
}

// Match exact lines with a longest common subsequence, so inserting a line
// doesn't mark the whole rest of the file. Bound both CPU and storage per pair.
export function lineChanges(left: string, right: string) {
  const [a, b] = [left, right].map((s) => s.replaceAll('\r\n', '\n').split('\n'))
  if (a.length * b.length > 1_000_000 || a.length + b.length > 5000) return null
  const width = b.length + 1
  const table = new Uint16Array((a.length + 1) * width)
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      const k = i * width + j
      table[k] = a[i] === b[j] ? 1 + table[k + width + 1] : Math.max(table[k + width], table[k + 1])
    }
  }
  const changed = [new Set<number>(), new Set<number>()]
  let i = 0,
    j = 0
  while (i < a.length || j < b.length) {
    const k = i * width + j
    if (a[i] === b[j]) {
      i++
      j++
    } else if (j === b.length || (i < a.length && table[k + width] >= table[k + 1])) changed[0].add(i++)
    else changed[1].add(j++)
  }
  return changed
}
