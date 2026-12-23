import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const read = (file) => readFileSync(file, 'utf8').replace(/\r\n/g, '\n').trim()
const run = (bin, args) =>
  execFileSync(bin, args, { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trim()
const dirs = (path) =>
  readdirSync(path, { withFileTypes: true })
    .filter((e) => e.isDirectory())
    .map((e) => join(path, e.name))

function terms(path) {
  const files = []
  for (const entry of readdirSync(path, { withFileTypes: true })) {
    if (!/^(?:license|licence|notice|copyright|copying|unlicense)/i.test(entry.name)) continue
    const name = join(path, entry.name)
    if (entry.isFile()) files.push(name)
    if (entry.isDirectory())
      for (const inner of readdirSync(name)) {
        const file = join(name, inner)
        if (statSync(file).isFile()) files.push(file)
      }
  }
  return files.sort().map(read).filter(Boolean)
}

// The dependency set comes from Cargo's platform-specific resolution and the
// pinned browser dependencies. Group identical files once without losing credit.
export function notices(target) {
  const catalog = JSON.parse(read('package.json'))
  const registry = dirs(join(process.env.CARGO_HOME ?? join(homedir(), '.cargo'), 'registry', 'src'))
  const docs = new Map()
  const records = []
  const missing = []
  function credit(title, license, url, files) {
    records.push([title, license, url].filter(Boolean).join(' | '))
    if (!files.length) missing.push([title, license, url])
    for (const text of files) {
      if (!docs.has(text)) docs.set(text, new Set())
      docs.get(text).add(title)
    }
  }
  for (const [name, version] of Object.entries(catalog.dependencies)) {
    const path = join('node_modules', name)
    const pkg = JSON.parse(read(join(path, 'package.json')))
    if (pkg.version !== version) throw Error('Dependencia sin actualizar ' + name)
    credit(
      name + ' ' + version,
      pkg.license,
      'https://www.npmjs.com/package/' + name + '/v/' + version,
      terms(path),
    )
  }
  const tree = (...which) =>
    run('cargo', [
      'tree',
      '--locked',
      '--offline',
      '--target',
      target,
      ...which,
      '--prefix',
      'none',
      '--format',
      '{p}|{l}|{r}',
      '-e',
      'normal',
    ]).split(/\r?\n/)
  // Puente travels inside the executable with its own dependencies.
  const lines = [...tree('--features', 'desktop'), ...tree('--package', 'puente')]
  const entries = new Set()
  for (const line of lines) {
    const [label, license] = line.replace(/ \(\*\)$/, '').split('|')
    const m = /^([a-zA-Z0-9_-]+) v([^\s]+)$/.exec(label)
    if (!m || entries.has(label)) continue
    entries.add(label)
    const [, name, version] = m
    const path = registry.map((d) => join(d, name + '-' + version)).find(existsSync)
    if (!path) throw Error('Falta el paquete local ' + label)
    const files = terms(path)
    // Some releases omit the repository's root license from the individual crates.
    const extra = {
      'alloc-stdlib': 'alloc-stdlib.txt',
      selectors: 'MPL-2.0.txt',
      'webview2-com': 'webview2-rs.txt',
      'webview2-com-sys': 'webview2-rs.txt',
    }[name]
    if (!files.length && extra) files.push(read(join('docs', 'licencias', extra)))
    credit(label, license, 'https://crates.io/crates/' + name + '/' + version, files)
  }
  const rust = join(run('rustc', ['--print', 'sysroot']), 'share', 'doc', 'rust', 'licenses')
  const files = ['MIT.txt', 'Apache-2.0.txt', 'Unicode-3.0.txt', 'LLVM-exception.txt']
    .map((name) => join(rust, name))
    .filter(existsSync)
  credit(
    run('rustc', ['--version']),
    'MIT OR Apache-2.0',
    'https://www.rust-lang.org/policies/licenses',
    files.map(read),
  )
  const bundled = readdirSync('dist')
    .filter((f) => f.endsWith('.LEGAL.txt'))
    .map((f) => read(join('dist', f)))
  const head = [
    'Nexo Terminal ' + catalog.version + ' · Componentes de terceros',
    'La lista incluye las bibliotecas de ejecución de Rust para ' +
      target +
      ', las dependencias de la interfaz y las tipografías.',
    'Cada componente conserva sus respectivos avisos de autor y condiciones. Los enlaces permiten consultar el código fuente de la versión indicada.',
    'SQLite se compila con libsqlite3-sys. https://sqlite.org/copyright.html',
    'Microsoft Edge WebView2 Runtime es un requisito del sistema. https://developer.microsoft.com/microsoft-edge/webview2/',
    '',
    ...records.sort(),
    '',
    'Avisos incluidos por el empaquetador de la interfaz',
    '',
    ...bundled,
  ]
  for (const [body, packages] of docs) {
    head.push('', '='.repeat(72), [...packages].sort().join(', '), '', body)
  }
  return { text: head.join('\n') + '\n', missing, count: records.length }
}
