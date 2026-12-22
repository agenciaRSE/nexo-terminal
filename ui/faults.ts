import { invoke } from '@tauri-apps/api/core'

export type Fault = 'ipc' | 'message' | 'page'

// Syntax errors quote the text being parsed and rejected commands may name a
// folder. Neither belongs in the log.
export function describeFault(error: unknown) {
  if (!(error instanceof Error)) {
    if (error === 'data not found') return error
    return error === null ? 'null' : typeof error
  }
  const safe = ['TypeError', 'RangeError', 'ReferenceError', 'AbortError', 'NetworkError']
  const text = safe.includes(error.name) ? error.name + ': ' + error.message : error.name
  const place = error.stack?.match(/[\w.-]+\.js:\d+:\d+/)?.[0]
  return place ? text + ' @ ' + place : text
}

// A fault that repeats must not fill the log nor keep the channel busy.
let left = 40
export function fault(kind: Fault, detail: string) {
  if (left-- <= 0) return
  // Tauri changes channel right after it warns. Wait, or this would fail too.
  window.setTimeout(() => void invoke('log_fault', { kind, detail }).catch(() => {}), 0)
}

export function watchFaults() {
  let pending = 0
  let failed = ''
  const send = window.fetch.bind(window)
  window.fetch = (input, init) => {
    const result = send(input, init)
    const url = typeof input === 'string' ? input : ''
    if (!url.includes('://ipc.localhost/')) return result
    const start = performance.now()
    const command = decodeURIComponent(url.split('/').pop() ?? '')
    pending++
    result.then(
      () => pending--,
      () => {
        pending--
        failed = `${command} · ${Math.round(performance.now() - start)} ms · ${pending} en curso`
      },
    )
    return result
  }
  const warn = console.warn.bind(console)
  console.warn = (...args: unknown[]) => {
    warn(...args)
    if (!String(args[0]).startsWith('IPC custom protocol failed')) return
    fault('ipc', describeFault(args[1]) + (failed && ' · ' + failed))
    failed = ''
  }
  const error = console.error.bind(console)
  console.error = (...args: unknown[]) => {
    error(...args)
    fault('page', 'consola · ' + describeFault(args[0]))
  }
  window.addEventListener('error', (e) => fault('page', describeFault(e.error)))
  window.addEventListener('unhandledrejection', (e) =>
    fault('page', 'promesa · ' + describeFault(e.reason)),
  )
}
