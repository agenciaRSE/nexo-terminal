import { test } from 'node:test'
import assert from 'node:assert/strict'
import { PromptHistory } from '../ui/prompt-history.ts'

const draft = (text = '', caret = text.length) => ({ text, caret })
const edge = () => true
const middle = () => false
const up = (h, entry = draft(), atEdge = edge) => h.move(-1, entry, atEdge)
const down = (h, entry, atEdge = edge) => h.move(1, entry, atEdge)

test('up walks sent messages newest first, down restores the exact draft and caret', () => {
  const h = new PromptHistory()
  const original = draft('  borrador 😊  ', 3)
  assert.equal(up(h, original), undefined)
  for (const text of ['primero', 'segundo', 'tercero']) h.remember(text)
  assert.equal(down(h, original), undefined)
  assert.deepEqual(up(h, original), draft('tercero'))
  assert.deepEqual(up(h, draft('tercero')), draft('segundo'))
  assert.deepEqual(up(h, draft('segundo')), draft('primero'))
  assert.equal(up(h, draft('primero')), undefined)
  assert.deepEqual(down(h, draft('primero')), draft('segundo'))
  assert.deepEqual(down(h, draft('segundo')), draft('tercero'))
  assert.deepEqual(down(h, draft('tercero')), original)
  assert.equal(down(h, original), undefined)
})

test('temporary edits survive a trip through older entries without overwriting sent text', () => {
  const h = new PromptHistory()
  h.remember('uno')
  h.remember('dos')
  assert.deepEqual(up(h), draft('dos'))
  const edit = draft('dos corregido', 2)
  assert.deepEqual(up(h, edit), draft('uno'))
  assert.deepEqual(down(h, draft('uno')), edit)
  assert.deepEqual(down(h, edit), draft())
  assert.deepEqual(up(h), draft('dos'))
  h.remember('tres')
  assert.deepEqual(up(h), draft('tres'))
})

test('multiline editing keeps native movement, repeated up recalls entire prior messages', () => {
  const h = new PromptHistory()
  h.remember('anterior')
  h.remember('línea 1\nlínea 2')
  const work = draft('borrador\nabierto', 10)
  assert.equal(up(h, work, middle), undefined)
  const recalled = up(h, work)
  assert.deepEqual(recalled, draft('línea 1\nlínea 2'))
  assert.equal(up(h, draft(recalled.text, 9), middle), undefined)
  assert.deepEqual(up(h, recalled, middle), draft('anterior'))
  assert.deepEqual(down(h, draft('anterior')), recalled)
  assert.deepEqual(down(h, recalled), work)
})

test('comparison edits skip the already visible last task and keep a separate history', () => {
  const h = new PromptHistory()
  const other = new PromptHistory()
  h.remember('uno')
  h.remember('dos')
  h.remember('dos')
  assert.equal(up(other), undefined)
  assert.deepEqual(up(h, draft('dos')), draft('uno'))
  assert.deepEqual(down(h, draft('uno')), draft('dos'))
  h.clear()
  assert.equal(up(h), undefined)
  assert.equal(down(h, draft('algo')), undefined)
})

test('holding up at the oldest multiline entry preserves the next down for the draft', () => {
  const h = new PromptHistory()
  h.remember('uno\ndos')
  const oldest = up(h)
  let intercepted = false
  h.handle(
    {
      key: 'ArrowUp',
      repeat: true,
      preventDefault: () => {
        intercepted = true
      },
    },
    { value: oldest.text, selectionStart: oldest.caret, selectionEnd: oldest.caret },
  )
  assert(intercepted)
  assert.deepEqual(down(h, oldest), draft())
})

test('recall is independent of the six-turn model context and bounded to 100 entries', () => {
  const h = new PromptHistory()
  for (let i = 0; i < 110; i++) h.remember('turno ' + i)
  let entry = draft()
  for (let i = 109; i >= 10; i--) {
    entry = up(h, entry)
    assert.deepEqual(entry, draft('turno ' + i))
  }
  assert.equal(up(h, entry), undefined)
  h.reset()
  assert.deepEqual(up(h), draft('turno 109'))
})

test('IME, selections, modified and unrelated keys are left to the editor', () => {
  const h = new PromptHistory()
  h.remember('prueba')
  const field = { value: '', selectionStart: 0, selectionEnd: 0 }
  for (const event of [
    { ctrlKey: true },
    { metaKey: true },
    { shiftKey: true },
    { altKey: true },
    { isComposing: true },
    { keyCode: 229 },
    { defaultPrevented: true },
    { key: 'Enter' },
  ]) {
    h.handle(
      { key: 'ArrowUp', ...event, preventDefault: () => assert.fail('native key was intercepted') },
      field,
    )
  }
  h.handle(
    { key: 'ArrowUp', preventDefault: () => assert.fail('selection changed') },
    { value: 'hola', selectionStart: 0, selectionEnd: 4 },
  )
  assert.deepEqual(up(h), draft('prueba'))
})
