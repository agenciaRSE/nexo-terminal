import { t } from './i18n.ts'
import { invoke } from '@tauri-apps/api/core'
import { note } from './dom.ts'
import type { State } from './state.ts'

const FIRST = 15_000
const EVERY = 6 * 60 * 60_000

/** Look for a published version and download it. Nexo never restarts by itself. */
export async function findUpdate(state: State, asked = false) {
  try {
    const version = await invoke<string | null>('check_update')
    state.dispatchEvent(new Event('version'))
    if (asked)
      note(
        version
          ? t('Nexo {0} está lista. Reinicia cuando quieras.', version)
          : t('Tienes la última versión.'),
      )
  } catch (e) {
    // Being offline is normal. The engine keeps the reason in its log.
    if (asked) note(String(e))
  }
}
export function watchUpdates(state: State) {
  const look = () => {
    if (state.prefs.updates) void findUpdate(state)
  }
  window.setTimeout(look, FIRST)
  window.setInterval(look, EVERY)
}
