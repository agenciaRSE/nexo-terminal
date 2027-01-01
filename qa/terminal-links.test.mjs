import { test } from 'node:test'
import assert from 'node:assert/strict'
import xterm from '@xterm/xterm'
import { installTerminalLinks } from '../ui/terminal-links.ts'

const ctrlClick = { isTrusted: true, ctrlKey: true, button: 0 }
const target = 'https://example.test/authorize?next=a%2Fb%3Fc&state=b+c&state=2#return'

function setup(t) {
  const term = new xterm.Terminal({ cols: 32, rows: 8 })
  t.after(() => term.dispose())
  const host = { title: '' }
  const opened = []
  let provider
  term.registerLinkProvider = (p) => {
    provider = p
    return { dispose() {} }
  }
  term.hasSelection = () => false
  installTerminalLinks(term, host, (url) => opened.push(url))
  return { term, host, opened, osc: term.options.linkHandler, provider }
}

test('Ctrl+click opens the actual OSC 8 target once and keeps login parameters out of the hint', (t) => {
  const { host, opened, osc } = setup(t)
  osc.hover({}, target)
  assert.match(host.title, /Ctrl \+ clic o botón central.*example\.test/)
  assert.doesNotMatch(host.title, /authorize|state|return/)
  assert.deepEqual(opened, [])
  osc.activate(ctrlClick, target)
  assert.deepEqual(opened, [target])
  osc.leave()
  assert.equal(host.title, '')
})

test('the middle button opens the link without Ctrl, even with text selected elsewhere', (t) => {
  const { term, opened, osc } = setup(t)
  const middle = { isTrusted: true, ctrlKey: false, button: 1 }
  osc.activate(middle, target)
  assert.deepEqual(opened, [target])
  term.hasSelection = () => true
  osc.activate(middle, target)
  assert.deepEqual(opened, [target, target])
  for (const change of [{ isTrusted: false }, { altKey: true }, { shiftKey: true }, { metaKey: true }])
    osc.activate({ ...middle, ...change }, target)
  assert.equal(opened.length, 2)
})

test('plain clicks, the right button, synthetic events and selecting text never launch a browser', (t) => {
  const { term, opened, osc } = setup(t)
  for (const change of [
    { ctrlKey: false },
    { isTrusted: false },
    { button: 2 },
    { altKey: true },
    { shiftKey: true },
    { metaKey: true },
  ]) {
    osc.activate({ ...ctrlClick, ...change }, target)
  }
  term.hasSelection = () => true
  osc.activate(ctrlClick, target)
  assert.deepEqual(opened, [])
})

test('plain URLs keep the same gesture and their complete address across wrapped rows', async (t) => {
  const { term, provider, opened } = setup(t)
  const url = 'http://localhost:8765/login?app=test&next=%2Fdocs#done'
  await new Promise((resolve) => term.write('See ' + url + '.', resolve))
  const links = await new Promise((resolve) => provider.provideLinks(2, resolve))
  assert.equal(links.length, 1)
  const [link] = links
  assert.equal(link.text, url)
  link.activate({ ...ctrlClick, ctrlKey: false }, link.text)
  assert.deepEqual(opened, [])
  link.activate(ctrlClick, link.text)
  assert.deepEqual(opened, [url])
})
