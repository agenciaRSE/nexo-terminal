import { terminalMessage } from './logic.ts'

type Piece = Uint8Array | { exit: number } | { lost: number } | null
const WAITS = [0, 200, 1000, 3000]
const LIMIT = 10_000

function timed<T>(promise: Promise<T>) {
  let timer: ReturnType<typeof setTimeout>
  const late = new Promise<never>((_, reject) => {
    timer = setTimeout(() => reject(new Error('timeout')), LIMIT)
  })
  return Promise.race([promise, late]).finally(() => clearTimeout(timer))
}

// Large blocks are announced and then read. A reading may fail, so it is
// repeated, and whatever arrives meanwhile waits to keep the order.
export class Inbox {
  private queue: { piece?: Piece }[] = []
  private read: (at: number) => Promise<unknown>
  private take: (piece: Piece) => void
  private open: () => boolean
  constructor(
    read: (at: number) => Promise<unknown>,
    take: (piece: Piece) => void,
    open: () => boolean,
  ) {
    this.read = read
    this.take = take
    this.open = open
  }
  push(message: unknown) {
    const { at, size } = (message ?? {}) as { at?: unknown; size?: unknown }
    if (typeof at === 'number' && typeof size === 'number') {
      const slot: { piece?: Piece } = {}
      this.queue.push(slot)
      void this.fetch(at, size).then((piece) => {
        slot.piece = piece
        this.drain()
      })
      return
    }
    this.queue.push({ piece: terminalMessage(message) })
    this.drain()
  }
  private async fetch(at: number, size: number): Promise<Piece> {
    for (const wait of WAITS) {
      if (wait) await new Promise((resolve) => setTimeout(resolve, wait))
      if (!this.open()) break
      try {
        const data = terminalMessage(await timed(this.read(at)))
        if (data instanceof Uint8Array && data.length === size) return data
      } catch {
        // Try again. The engine keeps the block until it is painted.
      }
    }
    return { lost: size }
  }
  private drain() {
    while (this.queue.length && this.queue[0].piece !== undefined) {
      const { piece } = this.queue.shift()!
      this.take(piece!)
    }
  }
}
