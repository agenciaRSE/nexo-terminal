// Optional synthetic usage. Only accepts an isolated QA DB of the debug desktop.
import { DatabaseSync } from 'node:sqlite'
import { join, relative, isAbsolute } from 'node:path'
import { realpathSync } from 'node:fs'

const root = realpathSync(join(process.env.LOCALAPPDATA, 'NexoBuild', 'qa'))
const session = process.argv[2] ?? ''
if (!/^mock[0-9]+$/.test(session)) throw Error('Indica una sesión de prueba mock seguida de un número.')
const path = realpathSync(join(root, session, 'data', 'usage.sqlite3'))
const sub = relative(root, path)
if (isAbsolute(sub) || sub.startsWith('..') || sub !== join(session, 'data', 'usage.sqlite3'))
  throw Error('La ruta no es de prueba.')
const store = new DatabaseSync(path)
if (store.prepare('SELECT count(*) AS n FROM runs WHERE task<0').get().n)
  throw Error('La serie ya existe.')
const add = store.prepare(
  'INSERT INTO runs (task,started,agent,provider,model,requested,duration,status,input,output,cached,usd) VALUES (?,?,?,?,?,?,?,?,?,?,?,?)',
)
const vote = store.prepare('INSERT INTO feedback (run,helpful) VALUES (?,?)')
const kinds = [
  ['shell', 'ollama', 'prueba:1b'],
  ['code', 'ollama', 'prueba:8b'],
  ['review', 'ollama', 'prueba:32b'],
  ['debug', 'codex', 'ejemplo-debug'],
  ['plan', 'claude', 'ejemplo-plan'],
]
let index = 0
store.exec('BEGIN')
for (let d = 0; d < 32; d++) {
  const n = 1 + ((7 * d + 5) % 13)
  for (let k = 0; k < n; k++) {
    const [agent, provider, model] = kinds[[0, 1, 1, 1, 2, 2, 3, 4][index % 8]]
    const started = Date.now() - d * 86400000 - k * 49000 - 1800000
    const ms = 400 + ((index * 131) % 9987)
    const ok = index % 17 !== 7
    const row = add.run(
      -++index,
      started,
      agent,
      provider,
      model,
      provider + ':' + model,
      ms,
      ok ? 'ok' : 'error',
      ok ? 1700 + k * 180 : null,
      ok ? 80 + index : null,
      ok ? 320 : null,
      provider === 'claude' && ok ? 0.003 * k : null,
    )
    if (ok && index % 3 === 0) vote.run(row.lastInsertRowid, index % 9 ? 1 : 0)
  }
}
store.exec('COMMIT')
store.close()
console.log('Registros de prueba añadidos', index)
