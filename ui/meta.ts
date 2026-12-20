import {
  Terminal,
  CodeXml,
  Bug,
  ScanSearch,
  Workflow,
  Zap,
  Scale,
  BrainCircuit,
  type IconNode,
} from 'lucide'
import type { Agent, Model, Provider, Strategy } from './types.ts'
import { el, icon } from './dom.ts'

export const roles: Record<Agent, { name: string; glyph: IconNode; detail: string; example: string }> = {
  shell: {
    name: 'Terminal',
    glyph: Terminal,
    detail: 'Encuentra comandos y explica sus opciones.',
    example: '¿Cómo puedo listar los diez archivos más grandes de esta carpeta y sus subcarpetas?',
  },
  code: {
    name: 'Código',
    glyph: CodeXml,
    detail: 'Escribe funciones, scripts y pruebas.',
    example:
      'Escribe una función en Rust que lea un fichero línea a línea con un límite de memoria y añade una prueba.',
  },
  debug: {
    name: 'Diagnóstico',
    glyph: Bug,
    detail: 'Analiza errores y propone cómo aislar la causa.',
    example: 'Ayúdame a diagnosticar este error. ¿Qué debería comprobar primero?',
  },
  review: {
    name: 'Revisión',
    glyph: ScanSearch,
    detail: 'Revisa cambios, detecta errores y sugiere pruebas.',
    example:
      'Revisa este fragmento y señala los errores más importantes. Incluye una prueba para cada caso.',
  },
  plan: {
    name: 'Planificación',
    glyph: Workflow,
    detail: 'Organiza decisiones, riesgos y pasos de implementación.',
    example:
      'Planifica la migración de una aplicación de consola a Rust por etapas, con pruebas y una forma de volver atrás.',
  },
}
export const agents = Object.keys(roles) as Agent[]
export const providers: Record<Provider, string> = {
  codex: 'Codex',
  claude: 'Claude Code',
  ollama: 'Ollama',
}
export const strategies: Record<Strategy, { label: string; glyph: IconNode; detail: string }> = {
  fast: { label: 'Rápido', glyph: Zap, detail: 'Da prioridad a los modelos ligeros.' },
  balanced: {
    label: 'Equilibrado',
    glyph: Scale,
    detail: 'Ajusta el modelo a la complejidad de cada tarea.',
  },
  quality: { label: 'Preciso', glyph: BrainCircuit, detail: 'Prefiere modelos de mayor capacidad.' },
}
export const tiers = { quick: 'Ligero', standard: 'General', deep: 'Avanzado' }
export const statusLabel = { ok: 'Completada', error: 'Error', cancelled: 'Cancelada' }
export function modelName(id: string) {
  if (id === 'default') return 'Predeterminado'
  if (['haiku', 'sonnet', 'opus'].includes(id)) return 'Claude ' + id[0].toUpperCase() + id.slice(1)
  return id.replace(/^gpt-/, 'GPT-')
}
export function modelLabel(m: Model) {
  return m.provider === 'claude' ? modelName(m.id) : providers[m.provider] + ' · ' + modelName(m.id)
}
export function roleIcon(agent: Agent, big = false) {
  return el('span', `role-icon ${agent}${big ? ' large' : ''}`, icon(roles[agent].glyph, big ? 21 : 15))
}
