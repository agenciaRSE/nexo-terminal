import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  allowedModels,
  providerChoices,
  switchProvider,
  suggest,
  validateComparison,
  formChoices,
  projectPaths,
  lineChanges,
  answerFiles,
  comparisonId,
  previewPages,
} from '../ui/compare-logic.ts'

const model = (provider, id, tier = 'standard') => ({ provider, id, tier, key: provider + ':' + id })
const models = [model('codex', 'a'), model('codex', 'b'), model('claude', 'c'), model('ollama', 'local')]

test('a CLI pending setup never replaces an active model or slips past a provider filter', () => {
  const pending = { ...model('kimi', 'default'), unavailable: 'Falta configurar Kimi' }
  const active = model('local', 'gguf/qwen')
  const catalog = [pending, active, ...models]
  assert.deepEqual(allowedModels(catalog, 'kimi'), [])
  assert.deepEqual(allowedModels(catalog, 'local'), [active])
  assert.deepEqual(allowedModels(catalog, null), [active, ...models])
  assert.equal(suggest([], catalog).model, active.key)
  assert.ok(
    validateComparison(
      [
        { agent: 'code', model: active.key },
        { agent: 'review', model: pending.key },
      ],
      catalog,
      'prueba',
    ),
  )
})

test('switching one session offers the real provider catalog and keeps a vanished choice explicit', () => {
  const pending = { ...model('kimi', 'default'), unavailable: 'Configura Kimi' }
  const a = model('opencode', 'lab/a')
  const b = model('opencode', 'lab/b')
  const catalog = [pending, a, b, ...models]
  assert.deepEqual(providerChoices(catalog, null, a.key), [
    'kimi',
    'opencode',
    'codex',
    'claude',
    'ollama',
  ])
  assert.deepEqual(providerChoices(catalog, 'codex', models[0].key), ['codex'])
  assert.deepEqual(providerChoices([a], null, 'local:gguf/missing'), ['local', 'opencode'])
  assert.equal(switchProvider(catalog, [{ agent: 'code', model: a.key }], 'opencode', 'code'), b.key)
  assert.equal(switchProvider(catalog, [{ agent: 'code', model: a.key }], 'opencode', 'plan'), a.key)
  assert.equal(switchProvider(catalog, [], 'kimi', 'code'), pending.key)
})

test('comparison defaults to distinct providers and respects a pinned provider', () => {
  const picks = []
  while (picks.length < 4) picks.push(suggest(picks, models))
  assert.deepEqual(
    picks.map((p) => p.model),
    ['codex:a', 'claude:c', 'ollama:local', 'codex:b'],
  )
  const local = allowedModels(models, 'ollama')
  const first = suggest([], local)
  const next = suggest([first], local)
  assert.equal(first.model, next.model)
  assert.notEqual(first.agent, next.agent)
  assert.equal(validateComparison([first, next], local, 'prueba'), '')
  assert.ok(validateComparison(picks, local, 'prueba'))
  assert.ok(validateComparison([first, first], local, 'prueba'))
  assert.ok(validateComparison([first, next], local, 'ñ'.repeat(8193)))
  assert.ok(validateComparison([first], local, 'prueba'))
  assert.ok(validateComparison([...picks, next], models, 'prueba'))
})

test('file selector is a stable union of completed projects including missing files', () => {
  const project = (...paths) => ({
    summary: '',
    files: paths.map((path) => ({ path, content: 'texto' })),
  })
  const paths = projectPaths([project('b.css', 'src/app.js'), undefined, project('a.html', 'b.css')])
  assert.deepEqual(paths, ['a.html', 'b.css', 'src/app.js'])
})

test('comparison highlights insertions, removals and changed lines without shifting the rest', () => {
  const changes = (a, b) => lineChanges(a, b).map((s) => [...s])
  assert.deepEqual(changes('a\r\nb', 'a\nb'), [[], []])
  assert.deepEqual(changes('a\nb\n', 'a\nx\nb\n'), [[], [1]])
  assert.deepEqual(changes('a\nx\nb', 'a\nb'), [[1], []])
  assert.deepEqual(changes('a\nb\nc', 'a\nñ\nc'), [[1], [1]])
  assert.deepEqual(changes('a\na\nb', 'a\nb'), [[1], []])
  assert.equal(lineChanges('x\n'.repeat(2000), 'a\n'.repeat(2000)), null)
  assert.equal(lineChanges('', 'a\n'.repeat(10000)), null)
})

test('saved comparisons get a sortable name that the engine accepts', () => {
  const id = comparisonId(
    '¿Rediseña https://ejemplo.es/ y MÁS cosas?\nsegunda línea larguísima',
    new Date(2026, 11, 3, 4, 5, 6),
  )
  assert.match(id, /^2026-12-03-040506-redisena-https-ejemplo-es-y-mas-cos-[a-z0-9]{4}$/)
  assert.match(comparisonId('日本', new Date()), /^[0-9][a-z0-9-]{8,79}$/)
})

test('a page is found in a cut project, a plain answer or separate code blocks', () => {
  const cut = 'Resumen\n<<<NEXO_FILE a.css>>>\nb{}\n<<<NEXO_END>>>\n<<<NEXO_FILE index.html>>>\n<h1>Ho'
  assert.deepEqual(answerFiles(cut), [
    { path: 'a.css', content: 'b{}\n' },
    { path: 'index.html', content: '<h1>Ho' },
  ])
  assert.equal(answerFiles('<!DOCTYPE html><p>x')[0].path, 'index.html')
  assert.equal(answerFiles('<svg viewBox="0 0 1 1"></svg>')[0].path, 'imagen.svg')
  const f = '```'
  const blocks =
    `Hola\n${f}html\n<link rel="stylesheet" href="css/x.css"><script src="./app.js"></script>\n${f}\n` +
    `${f}css\na{}\n${f}\n${f}js\nlet a\n${f}\n`
  assert.deepEqual(
    answerFiles(blocks).map((x) => [x.path, x.content.length > 0]),
    [
      ['index.html', true],
      ['css/x.css', true],
      ['app.js', true],
    ],
  )
  assert.deepEqual(answerFiles(`Usa esto\n${f}powershell\nGet-Date\n${f}`), [])
})

test('the preview starts at the main page and skips sources that need a build', () => {
  const file = (path, content = '') => ({ path, content })
  assert.deepEqual(
    previewPages([file('cursos/index.html'), file('contacto.html'), file('index.html'), file('a.svg')]),
    ['index.html', 'contacto.html', 'cursos/index.html'],
  )
  const vite = file('index.html', '<script type="module" src="/src/main.tsx"></script>')
  assert.deepEqual(previewPages([vite, file('src/main.tsx')]), [])
  assert.deepEqual(previewPages([file('b.svg'), file('a.svg'), file('x.js')]), ['a.svg', 'b.svg'])
})

test('a saved comparison brings back up to four different sessions', () => {
  const saved = ['a', 'a', 'b', 'c', 'd', 'e'].map((id) => ({ agent: 'code', model: 'codex:' + id }))
  const back = formChoices(saved, null)
  assert.deepEqual(
    back.map((c) => c.model),
    ['codex:a', 'codex:b', 'codex:c', 'codex:d'],
  )
  assert.notEqual(back[0], saved[0])
  const mixed = [
    { agent: 'code', model: 'claude:c' },
    { agent: 'code', model: 'codex:a' },
  ]
  assert.deepEqual(formChoices(mixed, 'codex'), [mixed[1]])
})
