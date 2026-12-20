import { Resvg } from '@resvg/resvg-js'
import { readFile, writeFile } from 'node:fs/promises'

const svg = await readFile('icons/mark.svg')
const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
const header = Buffer.alloc(6 + sizes.length * 16)
header.writeUInt16LE(1, 2)
header.writeUInt16LE(sizes.length, 4)
let offset = header.length
const images = sizes.map((size, index) => {
  const png = new Resvg(svg, { fitTo: { mode: 'width', value: size } }).render().asPng()
  const pos = 6 + index * 16
  header[pos] = header[pos + 1] = size % 256
  header.writeUInt16LE(1, pos + 4)
  header.writeUInt16LE(32, pos + 6)
  header.writeUInt32LE(png.length, pos + 8)
  header.writeUInt32LE(offset, pos + 12)
  offset += png.length
  return png
})
await writeFile('icons/icon.png', images.at(-1))
await writeFile('icons/icon.ico', Buffer.concat([header, ...images]))
