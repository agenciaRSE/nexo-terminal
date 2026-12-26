import { t } from './i18n.ts'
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
      note(t('No se pudieron guardar las preferencias.'))
    }
    this.dispatchEvent(new CustomEvent('prefs', { detail: next }))
  }
  show(page: Page) {
    this.page = page
    this.dispatchEvent(new Event('page'))
  }
  async refresh() {
    if (this.refreshing) return false
    this.refreshing = true
    this.dispatchEvent(new Event('detecting'))
    try {
      this.data.models = await invoke<Model[]>('refresh_models')
      return true
    } catch (e) {
      note(e)
      return false
    } finally {
      this.refreshing = false
      this.dispatchEvent(new Event('models'))
    }
  }
}
