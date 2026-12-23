// Sign the ZIP files of the current version, so that installed copies accept them as an update.
// «--new-key» creates the key pair once. The private key never enters the repository.
import {
  createHash,
  createPrivateKey,
  createPublicKey,
  generateKeyPairSync,
  sign,
  verify,
} from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'

const file =
  process.env.NEXO_UPDATE_KEY ?? join(process.env.LOCALAPPDATA, 'NexoBuild', 'nexo-update-key.pem')
const embedded = resolve('src', 'update-key.bin')
const raw = (key) => {
  const { x, y } = createPublicKey(key).export({ format: 'jwk' })
  return Buffer.concat([Buffer.from(x, 'base64url'), Buffer.from(y, 'base64url')])
}
if (process.argv.includes('--new-key')) {
  // A different key would leave every installed copy without updates.
  if (existsSync(file) || existsSync(embedded)) throw Error('Ya hay una clave de actualización.')
  const { privateKey } = generateKeyPairSync('ec', { namedCurve: 'P-256' })
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, privateKey.export({ type: 'pkcs8', format: 'pem' }), { flag: 'wx', mode: 0o600 })
  writeFileSync(embedded, raw(privateKey), { flag: 'wx' })
  console.log('Clave privada en ' + file + '. Guarda una copia fuera de este equipo.')
  process.exit()
}
const key = createPrivateKey(readFileSync(file))
if (!raw(key).equals(readFileSync(embedded)))
  throw Error('La clave privada no corresponde a src/update-key.bin.')
const version = JSON.parse(readFileSync('package.json', 'utf8')).version
const sha256 = Object.fromEntries(
  ['arm64', 'x64'].map((arch) => [
    arch,
    createHash('sha256')
      .update(readFileSync(resolve('release', `Nexo-Terminal-${version}-windows-${arch}.zip`)))
      .digest('hex'),
  ]),
)
const data = Buffer.from(JSON.stringify({ version, sha256 }, null, 2) + '\n')
const options = { key, dsaEncoding: 'ieee-p1363' }
const signature = sign('sha256', data, options)
if (!verify('sha256', data, { ...options, key: createPublicKey(key) }, signature))
  throw Error('Firma incorrecta.')
writeFileSync('release/nexo-update.json', data)
writeFileSync('release/nexo-update.json.sig', signature.toString('hex') + '\n')
console.log(
  `Nexo ${version} firmado. Sube a la release los dos ZIP, SHA256SUMS.txt, nexo-update.json y nexo-update.json.sig`,
)
