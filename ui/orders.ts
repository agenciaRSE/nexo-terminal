import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { note } from './dom.ts'
import type { Order } from './types.ts'

// Another application of this user leaves a task. The engine repeats it until
// the tab is confirmed, so an id that is already open is only confirmed again.
export async function watchOrders(room: () => number, open: (order: Order) => boolean) {
  const seen = new Set<string>()
  let busy = false
  async function take() {
    if (busy) return
    busy = true
    try {
      for (const order of await invoke<Order[]>('take_orders', { room: room() })) {
        if (!seen.has(order.id)) {
          if (!open(order)) continue
          seen.add(order.id)
        }
        await invoke('order_opened', { id: order.id })
      }
    } catch (e) {
      note(e)
    } finally {
      busy = false
    }
  }
  await listen('orders', () => void take())
  await take()
}
