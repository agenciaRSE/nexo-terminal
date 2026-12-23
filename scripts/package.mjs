// Produce one portable ZIP from an already compiled Windows release.
// The target must be explicit when cross-compiling. No credentials or developer tools are distributed.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync, mkdirSync, copyFileSync, readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { resolve, join } from 'node:path'
import { notices } from './notices.mjs'

const platforms = {
  arm64: { target: 'aarch64-pc-windows-msvc', machine: 0xaa64 },
  x64: { target: 'x86_64-pc-windows-msvc', machine: 0x8664 },
}
// The tar of Git Bash reads «C:» as a remote host.
const tar = join(process.env.SystemRoot, 'System32', 'tar.exe')
const arch = process.argv[2] ?? process.arch
if (process.platform !== 'win32' || !Object.hasOwn(platforms, arch))
  throw Error('Usa Windows y selecciona arm64 o x64.')
const { target, machine } = platforms[arch]
const version = JSON.parse(readFileSync('package.json', 'utf8')).version
const host = execFileSync('rustc', ['-vV'], { encoding: 'utf8' })
  .match(/^host: (.+)$/m)?.[1]
  ?.trim()
const source = resolve('target', host === target ? '' : target, 'release', 'nexo.exe')
const exe = readFileSync(source)
const offset = exe.readUInt32LE(0x3c)
if (
  exe[0] !== 77 ||
  exe[1] !== 90 ||
  exe.readUInt32LE(offset) !== 0x4550 ||
  exe.readUInt16LE(offset + 4) !== machine
)
  throw Error('El binario no corresponde a ' + arch)
if (exe.includes('NEXO_QA_PORT') || exe.includes('NEXO_QA_HOME'))
  throw Error('El binario contiene opciones de desarrollo.')
// Panic messages keep the path of each source file, which includes the user name.
const text = exe.toString('latin1').toLowerCase()
const home = Buffer.from(homedir().toLowerCase()).toString('latin1')
if ([home, home.replaceAll('\\', '/')].some((path) => text.includes(path)))
  throw Error('El binario contiene rutas de tu usuario. Compila con --remap-path-prefix.')
const current = execFileSync(
  'powershell.exe',
  [
    '-NoProfile',
    '-Command',
    '[Diagnostics.FileVersionInfo]::GetVersionInfo($env:NEXO_VER_FILE).ProductVersion',
  ],
  {
    encoding: 'utf8',
    env: { ...process.env, NEXO_VER_FILE: source },
  },
).trim()
if (current !== version) throw Error('Vuelve a compilar el escritorio. Versión encontrada ' + current)
// Not the folder of an installed copy, whose executable may be running.
const dir = resolve('release', version, 'windows-' + arch)
mkdirSync(dir, { recursive: true })
const zip = resolve('release', `Nexo-Terminal-${version}-windows-${arch}.zip`)
const digest = (b) => createHash('sha256').update(b).digest('hex')
const sum = (f) => digest(readFileSync(join(dir, f))) + '  ' + f
const thirdParty = notices(target)
if (thirdParty.missing.length)
  throw Error('Revisa los avisos pendientes de ' + thirdParty.missing.map((item) => item[0]).join(', '))
const readme = readFileSync('docs/LEEME.txt', 'utf8')
  .replaceAll('{{VERSION}}', version)
  .replaceAll('{{ARCH}}', arch === 'arm64' ? 'ARM64' : 'x64')
copyFileSync(source, join(dir, 'Nexo.exe'))
writeFileSync(join(dir, 'LEEME.txt'), readme)
copyFileSync('LICENSE', join(dir, 'LICENCIA.txt'))
writeFileSync(join(dir, 'LICENCIAS.txt'), thirdParty.text)
const members = ['Nexo.exe', 'LEEME.txt', 'LICENCIA.txt', 'LICENCIAS.txt']
writeFileSync(join(dir, 'SHA256SUMS.txt'), members.map(sum).join('\n') + '\n')
members.push('SHA256SUMS.txt')
execFileSync(tar, ['-a', '-cf', zip, '-C', dir, ...members])
const listing = execFileSync(tar, ['-tf', zip], { encoding: 'utf8' }).trim().split(/\r?\n/)
if (listing.join() !== members.join()) throw Error('El ZIP no tiene el contenido esperado')
for (const name of members) {
  const payload = execFileSync(tar, ['-xOf', zip, name], { maxBuffer: 128 * 1024 * 1024 })
  if (digest(payload) !== digest(readFileSync(join(dir, name))))
    throw Error('No coincide el fichero ' + name)
}
const packs = readdirSync('release').filter((f) =>
  Object.keys(platforms).some((arch) => f === 'Nexo-Terminal-' + version + '-windows-' + arch + '.zip'),
)
const sums = packs.sort().map((f) => digest(readFileSync(join('release', f))) + '  ' + f)
writeFileSync('release/SHA256SUMS.txt', sums.join('\n') + '\n')
console.log(`Nexo ${version} Windows ${arch} · ${thirdParty.count} componentes · ZIP verificado`)
console.log(zip)
console.log(sum('Nexo.exe'))
