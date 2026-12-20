// Isolated protocol fixture for the debug desktop. Never calls a live model.
import { createServer } from 'node:http'
import { setTimeout as delay } from 'node:timers/promises'

const models = [
  { name: 'prueba:1b', size: 800_000_000 },
  { name: 'prueba:8b', size: 5_100_000_000 },
  { name: 'prueba:32b', size: 19_200_000_000 },
]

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
  if (query.includes('FAIL')) return res.writeHead(503).end()
  const check = Boolean(payload.respuesta_candidata)
  const answer = check
    ? 'Revisión de prueba. Este comando solo muestra la fecha del equipo.'
    : 'Respuesta de prueba. Para consultar la fecha, usa este comando en PowerShell.'
  res.writeHead(200, { 'Content-Type': 'application/x-ndjson' })
  for (const content of [
    answer,
    '\n\n```powershell\n',
    'Get-Date\n```',
    '\n\nComprueba la salida antes de continuar.',
  ]) {
    if (res.destroyed) return
    res.write(JSON.stringify({ model, message: { role: 'assistant', content }, done: false }) + '\n')
    await delay(query.includes('SLOW') ? 4000 : 75)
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
