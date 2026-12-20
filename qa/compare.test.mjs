import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  allowedModels,
  suggest,
  validateComparison,
  projectPaths,
  lineChanges,
} from '../ui/compare-logic.ts'

const model = (provider, id, tier = 'standard') => ({ provider, id, tier, key: provider + ':' + id })
const models = [model('codex', 'a'), model('codex', 'b'), model('claude', 'c'), model('ollama', 'local')]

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
