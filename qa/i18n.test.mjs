import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { en } from '../ui/en.ts'
import { endings, engine } from '../ui/en-engine.ts'
import { pickLanguage, t, toEnglish, tr } from '../ui/i18n.ts'

const holes = (text) => (text.match(/\{\d?\}/g) ?? []).sort().join()

test('follows Windows unless a language is chosen', () => {
  assert.equal(pickLanguage('auto', 'es-MX'), 'es')
  assert.equal(pickLanguage(undefined, 'es'), 'es')
  assert.equal(pickLanguage('auto', 'en-US'), 'en')
  assert.equal(pickLanguage('auto', 'fr-FR'), 'en')
  assert.equal(pickLanguage('es', 'en-US'), 'es')
  assert.equal(pickLanguage('en', 'es-ES'), 'en')
})
test('every translation keeps its values and outer spaces', () => {
  for (const [spanish, english] of [...Object.entries(en), ...Object.entries(engine)]) {
    assert.equal(holes(english), holes(spanish), spanish)
    assert.ok(english.trim(), spanish)
    if (/^ |^[^{]* $/.test(spanish))
      assert.equal(/^ /.test(english) || / $/.test(english), true, spanish)
    assert.doesNotMatch(english, /[áéíóúñ¿¡«»]/, spanish)
  }
  assert.equal(t('{0} de {1}', 2, 3), '2 de 3')
  assert.equal(tr('Sesión cerrada.'), 'Sesión cerrada.')
})
test('translates engine messages with values, errors and joined reasons', () => {
  assert.equal(toEnglish('Sesión cerrada.'), 'Session closed.')
  assert.equal(toEnglish('Error: Sesión cerrada.'), 'Error: Session closed.')
  assert.equal(
    toEnglish('Ya existe «a $& b» en esa ubicación.'),
    '“a $& b” already exists in that location.',
  )
  assert.equal(
    toEnglish(
      'Prioriza la rapidez con el historial local de errores y tiempos y una segunda opinión de otro proveedor',
    ),
    'Prioritises speed, using the local history of errors and times, with a second opinion from another provider',
  )
  assert.equal(toEnglish('Access denied (os error 5)'), 'Access denied (os error 5)')
})
test('every message of the engine has its English text', () => {
  // Instructions for the models are not shown to anyone.
  const prompts =
    /^(Eres |Actúa como|Diagnostica el fallo|Distingue los|Contrasta |Entrega un|Tu entrega|<|\{\}\n)/
  const read = (dir) =>
    readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
      e.isDirectory()
        ? read(join(dir, e.name))
        : e.name.endsWith('.rs') && e.name !== 'tests.rs'
          ? [readFileSync(join(dir, e.name), 'utf8')]
          : [],
    )
  const missing = new Set()
  for (const file of read('src')) {
    const code = file
      .split(/#\[cfg\(test\)\]\r?\nmod /)[0]
      .replace(/^\s*\/\/.*$/gm, '')
      .replace(/'\\?"'/g, '')
    for (const [, plain, body] of code.matchAll(/r"([^"]*)"|"((?:[^"\\]|\\[\s\S])*)"/g)) {
      const text = (
        plain ??
        body
          .replace(/\\\r?\n\s*/g, '')
          .replace(/\\"/g, '"')
          .replace(/\\n/g, '\n')
      ).replace(/\{\w+\}/g, '{}')
      if (/^[A-ZÁÉÍÓÚ«{].* .*[.…]$/s.test(text) && !prompts.test(text) && !/^You are /.test(text))
        if (!Object.hasOwn(engine, text)) missing.add(text)
    }
  }
  assert.deepEqual([...missing], [])
  assert.equal(Object.keys(endings).length, 3)
})
