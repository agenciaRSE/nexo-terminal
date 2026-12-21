import { providers, type Agent, type Model, type Project, type Provider } from './types.ts'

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

export function validateComparison(choices: Choice[], models: Model[], prompt: string) {
  if (choices.length < 2 || choices.length > 4) return 'Elige entre dos y cuatro sesiones.'
  if (choices.some((c) => !models.some((m) => !m.unavailable && m.key === c.model)))
    return 'Hay un modelo que ya no está disponible. Elige otro antes de comparar.'
  if (
    choices.some((c, i) => choices.slice(0, i).some((o) => o.agent === c.agent && o.model === c.model))
  )
    return 'Cambia el agente o el modelo de una de las sesiones repetidas.'
  if (new TextEncoder().encode(prompt).length > 16384)
    return 'La tarea supera los 16 KiB. Acorta el texto.'
  return ''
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
