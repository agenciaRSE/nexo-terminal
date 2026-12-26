import { t } from './i18n.ts'
import { Channel, invoke } from '@tauri-apps/api/core'

// Both views use the same Rust job registry. ID 0 is never a live request.
let lastId = 0
export function nextRequestId() {
  return ++lastId
}

// A large event can travel over IPC after the small command response.
// Consume ordered channel events until the view has seen every end marker.
export async function collectEvents<Event, Result = void>(
  command: 'ask' | 'compare',
  args: Record<string, unknown>,
  receive: (event: Event) => boolean,
): Promise<Result> {
  const events = new Channel<Event>()
  let drained!: () => void
  const received = new Promise<void>((resolve) => {
    drained = resolve
  })
  let open = true
  events.onmessage = (event) => {
    if (open && receive(event)) drained()
  }
  let timer = 0
  try {
    const result = await invoke<Result>(command, { ...args, events })
    await Promise.race([
      received,
      new Promise<never>((_, reject) => {
        timer = window.setTimeout(
          () => reject(new Error(t('Se interrumpió la entrega de la respuesta.'))),
          8000,
        )
      }),
    ])
    return result
  } finally {
    open = false
    clearTimeout(timer)
  }
}
