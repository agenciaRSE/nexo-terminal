import { en } from './en.ts'
import { endings, engine } from './en-engine.ts'
import type { Settings } from './types.ts'

/** The chosen language, or the one of Windows. Other languages get English. */
export function pickLanguage(chosen: unknown, system: string): 'es' | 'en' {
  if (chosen === 'es' || chosen === 'en') return chosen
  return /^es\b/i.test(system) ? 'es' : 'en'
}
function saved(): Settings['language'] | undefined {
  try {
    return JSON.parse(localStorage.getItem('nexo-prefs-1') ?? '{}')?.language
  } catch {
    return undefined
  }
}
// Fixed while the window is open: rebuilding it would close the sessions.
// The tests run without a window and read the Spanish texts.
export const language = typeof window === 'undefined' ? 'es' : pickLanguage(saved(), navigator.language)
export const locale = language === 'es' ? 'es-ES' : 'en-GB'

const fill = (text: string, args: unknown[]) =>
  text.replace(/\{(\d)\}/g, (_, i: string) => String(args[Number(i)]))
export function t(text: keyof typeof en, ...args: unknown[]) {
  return fill(language === 'en' ? en[text] : text, args)
}

let patterns: [RegExp, string][] | undefined
/** English for a message of the engine. Unknown texts, such as Windows errors, stay as they are. */
export function toEnglish(raw: string): string {
  const exact = engine[raw] ?? (Object.hasOwn(en, raw) ? en[raw as keyof typeof en] : undefined)
  if (exact !== undefined) return exact
  for (const [end, translated] of Object.entries(endings))
    if (raw.endsWith(end)) return toEnglish(raw.slice(0, -end.length)) + translated
  patterns ??= Object.entries(engine)
    .filter(([key]) => key.includes('{}'))
    .map(([key, text]) => [
      new RegExp('^' + key.replace(/[.*+?^$()|[\]\\]/g, '\\$&').replaceAll('{}', '([^]+?)') + '$'),
      text,
    ])
  for (const [pattern, text] of patterns) {
    const found = pattern.exec(raw)
    if (found) {
      let i = 0
      return text.replaceAll('{}', () => found[++i])
    }
  }
  return raw.startsWith('Error: ') ? 'Error: ' + toEnglish(raw.slice(7)) : raw
}
/** Messages that come from the engine, in the language of the interface. */
export function tr(message: unknown) {
  return language === 'en' ? toEnglish(String(message)) : String(message)
}
