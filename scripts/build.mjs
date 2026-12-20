import { build } from 'esbuild'
import { copyFile, mkdir, readFile, readdir, unlink } from 'node:fs/promises'
import { gzipSync } from 'node:zlib'
import { join } from 'node:path'

await mkdir('dist', { recursive: true })
const { metafile } = await build({
  entryPoints: ['ui/app.ts', 'ui/app.css'],
  outdir: 'dist',
  bundle: true,
  minify: true,
  format: 'esm',
  splitting: true,
  platform: 'browser',
  target: 'chrome120',
  metafile: true,
  legalComments: 'external',
  assetNames: '[name]-[hash]',
  chunkNames: 'module-[hash]',
  loader: { '.woff2': 'file' },
  logLevel: 'warning',
})
await copyFile('ui/index.html', 'dist/index.html')
await copyFile('icons/mark.svg', 'dist/mark.svg')
const outputs = new Set([
  ...Object.keys(metafile.outputs).map((file) => file.split('/').pop()),
  'index.html',
  'mark.svg',
])
for (const file of await readdir('dist')) {
  if (!outputs.has(file) && /^(?:module-|inter-|jetbrains-)|\.LEGAL\.txt$/.test(file)) {
    await unlink(join('dist', file))
  }
}
let total = 0
for (const file of outputs) {
  if (!file.endsWith('.txt')) total += gzipSync(await readFile(join('dist', file))).length
}
console.log(`Interfaz comprimida: ${Math.ceil(total / 1024)} KiB`)
