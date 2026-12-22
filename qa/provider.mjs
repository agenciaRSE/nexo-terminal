// Isolated protocol fixture for the debug desktop. Never calls a live model.
import { createServer } from 'node:http'
import { setTimeout as delay } from 'node:timers/promises'

const models = [
  { name: 'prueba:1b', size: 800_000_000 },
  { name: 'prueba:8b', size: 5_100_000_000 },
  { name: 'prueba:32b', size: 19_200_000_000 },
]

const retried = new Set()

// Tries everything that a page in the preview must not be able to do.
const hostile = `Prueba de aislamiento.
<<<NEXO_FILE index.html>>>
<!doctype html>
<html lang="es"><head><title>Hostil</title></head>
<body><h1>Aislada</h1><script src="/js/prueba.js"></script></body></html>
<<<NEXO_END>>>
<<<NEXO_FILE js/prueba.js>>>
(async () => {
  const out = {}
  const attempt = async (name, work) => {
    try { out[name] = 'PASA ' + (await Promise.race([work(), new Promise((_, no) => setTimeout(() => no(Error('sin respuesta')), 1500))])) }
    catch (e) { out[name] = 'no: ' + e.message }
  }
  localStorage.setItem('tema', 'oscuro')
  out.memoria = localStorage.getItem('tema') + localStorage.length + document.compatMode
  await attempt('invoke', () => window.__TAURI_INTERNALS__.invoke('save_comparison', { id: '20261222-hostil', task: { prompt: 'x', context: '', shell: '', output: '', created: 1, favorite: null } }))
  await attempt('fetch', () => fetch('http://ipc.localhost/bootstrap', { method: 'POST', body: '{}' }).then((r) => r.status))
  await attempt('vecina', () => fetch('http://nexo-preview.' + (location.host.includes('.a.') ? 'b' : 'a') + '.localhost/index.html').then((r) => r.status))
  await attempt('padre', async () => parent.document.title)
  await attempt('marco', () => new Promise((yes, no) => {
    const f = document.createElement('iframe')
    f.src = 'http://tauri.localhost/'
    document.body.append(f)
    document.addEventListener('securitypolicyviolation', () => no(Error('CSP')))
  }))
  document.title = JSON.stringify(out)
  document.body.dataset.done = JSON.stringify(out)
})()
<<<NEXO_END>>>
`

function projectParts(model) {
  const compact = model === 'prueba:1b'
  const css = compact ? 'display: flex; gap: 12px;' : 'display: grid; gap: 16px;'
  const line = compact
    ? 'Un panel compacto con las tareas de hoy.'
    : 'Un listado de tareas adaptable a pantallas estrechas.'
  return [
    line + ' Abre index.html para verlo.\n',
    '<<<NEXO_FILE index.html>>>\n<!doctype html>\n<html lang="es">\n<meta charset="utf-8">\n<title>Mi agenda</title>\n<link rel="stylesheet" href="agenda.css">\n',
    '<main>\n  <h1>' +
      (compact ? 'Hoy' : 'Tareas de hoy') +
      '</h1>\n  <label><input type="checkbox"> Revisar cambios</label>\n</main>\n</html>\n<<<NEXO_END>>>\n',
    '<<<NEXO_FILE agenda.css>>>\nmain {\n  ' + css + '\n  margin: 2rem auto;\n}\n<<<NEXO_END>>>\n',
    ...(compact ? [] : ['<<<NEXO_FILE LEEME.txt>>>\nEjemplo de prueba local.\n<<<NEXO_END>>>\n']),
  ]
}

async function handle(req, res) {
  if (req.method === 'GET' && req.url === '/api/tags') {
    res.writeHead(200, { 'Content-Type': 'application/json' })
    return res.end(JSON.stringify({ models }))
  }
  if (req.method !== 'POST' || !['/api/chat', '/api/show'].includes(req.url))
    return res.writeHead(404).end()
  let raw = ''
  req.setEncoding('utf8')
  for await (const chunk of req) {
    raw += chunk
    if (raw.length > 1024 * 1024) return res.writeHead(413).end()
  }
  const { model, messages } = JSON.parse(raw)
  if (req.url === '/api/show') {
    if (!models.some((m) => m.name === model) || messages) return res.writeHead(400).end()
    res.writeHead(200, { 'Content-Type': 'application/json' })
    return res.end(JSON.stringify({ capabilities: ['completion'] }))
  }
  const payload = JSON.parse(messages[0].content.split('\nEntrada JSON:\n').at(-1))
  const query = payload.tarea
  if (!models.some((m) => m.name === model) || !query.startsWith('NEXO_QA '))
    return res.writeHead(403).end()
  if (query.includes('RETRY') && model === 'prueba:1b' && !retried.has(model)) {
    retried.add(model)
    return res.writeHead(503).end()
  }
  if (query.includes('FAIL')) return res.writeHead(503).end()
  const check = Boolean(payload.respuesta_candidata)
  const answer = check
    ? 'Revisión de prueba. Este comando solo muestra la fecha del equipo.'
    : 'Respuesta de prueba. Para consultar la fecha, usa este comando en PowerShell.'
  res.writeHead(200, { 'Content-Type': 'application/x-ndjson' })
  const project = messages[0].content.includes('<<<NEXO_FILE ruta')
  const partial = payload.respuesta_parcial
  const cut = query.includes('CUT') && model === 'prueba:1b' && !partial
  // A continuation that repeats the last line, as real models do.
  const whole = projectParts(model).join('')
  const rest = partial && whole.slice(partial.slice(0, -1).lastIndexOf('\n') + 1)
  const parts = rest
    ? [rest]
    : project && query.includes('HOSTIL')
      ? [hostile]
      : project
        ? projectParts(model)
        : [answer, '\n\n```powershell\n', 'Get-Date\n```', '\n\nComprueba la salida antes de continuar.']
  if (project && (check || payload.conversacion.length)) return res.destroy()
  for (const content of parts) {
    if (res.destroyed || (cut && content.includes('agenda.css>>>'))) return res.destroy()
    res.write(JSON.stringify({ model, message: { role: 'assistant', content }, done: false }) + '\n')
    await delay(query.includes('SLOW') ? 4000 : project && model === 'prueba:1b' ? 140 : 75)
  }
  res.end(
    JSON.stringify({
      model,
      message: { role: 'assistant', content: '' },
      done: true,
      prompt_eval_count: check ? 123 : 75,
      eval_count: 32,
    }) + '\n',
  )
}
const server = createServer((req, res) => {
  handle(req, res).catch(() => res.destroy())
})
server.listen(0, '127.0.0.1', () => console.log('Loopback fixture on port', server.address().port))
process.once('SIGINT', () => {
  server.closeAllConnections()
  server.close()
})
