import { t } from './i18n.ts'
import type { Terminal } from '@xterm/xterm'
import { WebLinksAddon } from '@xterm/addon-web-links'

export function installTerminalLinks(term: Terminal, host: HTMLElement, open: (url: string) => void) {
  const links = {
    activate(event: MouseEvent, url: string) {
      // xterm also activates on mouseup after a selection within a single link.
      if (
        event.isTrusted &&
        event.button === 0 &&
        event.ctrlKey &&
        !event.shiftKey &&
        !event.altKey &&
        !event.metaKey &&
        !term.hasSelection()
      )
        open(url)
    },
    hover(_event: MouseEvent, url: string) {
      // OSC 8 labels can hide the real destination. Keep login parameters private.
      host.title = t('Ctrl + clic para abrir {0}', new URL(url).origin)
    },
    leave() {
      host.title = ''
    },
  }
  term.options.linkHandler = links
  term.loadAddon(new WebLinksAddon(links.activate, links))
}
