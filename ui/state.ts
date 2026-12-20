import { invoke } from '@tauri-apps/api/core'
import type { Boot, Model, Page, Settings } from './types.ts'
import { readSettings } from './logic.ts'
import { note } from './dom.ts'

export class State extends EventTarget {
  readonly data: Boot
  readonly prefs: Settings
  page: Page = 'terminal'
  refreshing = false
  constructor(boot: Boot) {
    super()
    this.data = boot
    this.prefs = readSettings(localStorage.getItem('nexo-prefs-1'))
    if (!boot.shells.some((s) => s.id === this.prefs.shell)) this.prefs.shell = boot.shells[0]?.id ?? ''
  }
  save(next: Partial<Settings>) {
    Object.assign(this.prefs, next)
    try {
      localStorage.setItem('nexo-prefs-1', JSON.stringify(this.prefs))
    } catch {
      note('No se pudieron guardar las preferencias.')
    }
    this.dispatchEvent(new CustomEvent('prefs', { detail: next }))
  }
  show(page: Page) {
    this.page = page
    this.dispatchEvent(new Event('page'))
  }
  async refresh() {
    if (this.refreshing) return
    this.refreshing = true
    try {
      this.data.models = await invoke<Model[]>('refresh_models')
    } catch (e) {
      note(e)
    } finally {
      this.refreshing = false
      this.dispatchEvent(new Event('models'))
    }
  }
}
