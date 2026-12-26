import { t } from './i18n.ts'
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
import { providers, type Agent, type Model, type Strategy } from './types.ts'
import { el, icon } from './dom.ts'
import { formatModel } from './logic.ts'

export const roles: Record<Agent, { name: string; glyph: IconNode; detail: string; example: string }> = {
  shell: {
    name: 'Terminal',
    glyph: Terminal,
    detail: t('Encuentra comandos y explica sus opciones.'),
    example: t('¿Cómo puedo listar los diez archivos más grandes de esta carpeta y sus subcarpetas?'),
  },
  code: {
    name: t('Código'),
    glyph: CodeXml,
    detail: t('Escribe funciones, scripts y pruebas.'),
    example: t(
      'Escribe una función en Rust que lea un fichero línea a línea con un límite de memoria y añade una prueba.',
    ),
  },
  debug: {
    name: t('Diagnóstico'),
    glyph: Bug,
    detail: t('Analiza errores y propone cómo aislar la causa.'),
    example: t('Ayúdame a diagnosticar este error. ¿Qué debería comprobar primero?'),
  },
  review: {
    name: t('Revisión'),
    glyph: ScanSearch,
    detail: t('Revisa cambios, detecta errores y sugiere pruebas.'),
    example: t(
      'Revisa este fragmento y señala los errores más importantes. Incluye una prueba para cada caso.',
    ),
  },
  plan: {
    name: t('Planificación'),
    glyph: Workflow,
    detail: t('Organiza decisiones, riesgos y pasos de implementación.'),
    example: t(
      'Planifica la migración de una aplicación de consola a Rust por etapas, con pruebas y una forma de volver atrás.',
    ),
  },
}
export const agents = Object.keys(roles) as Agent[]
export { providers }
export const strategies: Record<Strategy, { label: string; glyph: IconNode; detail: string }> = {
  fast: { label: t('Rápido'), glyph: Zap, detail: t('Da prioridad a los modelos ligeros.') },
  balanced: {
    label: t('Equilibrado'),
    glyph: Scale,
    detail: t('Ajusta el modelo a la complejidad de cada tarea.'),
  },
  quality: {
    label: t('Preciso'),
    glyph: BrainCircuit,
    detail: t('Prefiere modelos de mayor capacidad.'),
  },
}
export const tiers = { quick: t('Ligero'), standard: 'General', deep: t('Avanzado') }
export const statusLabel = { ok: t('Completada'), error: 'Error', cancelled: t('Cancelada') }
export { formatModel as modelName }
export function modelLabel(m: Model) {
  const name = m.label ?? formatModel(m.id)
  return m.provider === 'claude' ? name : providers[m.provider] + ' · ' + name
}
export function roleIcon(agent: Agent, big = false) {
  return el('span', `role-icon ${agent}${big ? ' large' : ''}`, icon(roles[agent].glyph, big ? 21 : 15))
}
