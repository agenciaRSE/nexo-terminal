import { t } from './i18n.ts'
export type Agent = 'shell' | 'code' | 'debug' | 'review' | 'plan'
export const providers = {
  codex: 'Codex',
  claude: 'Claude Code',
  antigravity: 'Antigravity',
  opencode: 'OpenCode',
  kimi: 'Kimi Code',
  deepseek: 'DeepSeek Harness',
  warp: 'Warp',
  local: t('Locales'),
  ollama: 'Ollama',
} as const
export type Provider = keyof typeof providers
export type TerminalClient =
  | { provider: Provider; program?: never }
  | { program: string; provider?: never }
export type Tier = 'quick' | 'standard' | 'deep'
export type Strategy = 'fast' | 'balanced' | 'quality'
export type Status = 'ok' | 'error' | 'cancelled'
export type Activity = 'idle' | 'working' | 'waiting'
export type Conversation = { provider: Provider; id: string; cwd?: string }
export type SavedPane = { shell: string; folder: string; session?: Conversation }
export type SavedTab = { panes: SavedPane[]; active: number }
export type Saved = { tabs: SavedTab[]; selected: number }
export type Ended = { pane: number; status: Status; delivered: boolean }
export type Mark = '' | 'working' | 'done' | 'error' | 'waiting'
/** An agent that can be started by typing `command` in a terminal. */
export type AgentCli = { command: string; name: string }
export type Shell = { id: string; name: string }
export type Model = {
  provider: Provider
  id: string
  tier: Tier
  key: string
  label?: string
  unavailable?: string
}
export type Boot = {
  shells: Shell[]
  home: string
  models: Model[]
  persistent: boolean
  version: string
  arch: string
}
export type Step = { agent: Agent; model: Model; reason: string }
export type Plan = { reason: string; steps: Step[] }
export type Exchange = { question: string; answer: string }
export type Usage = {
  input: number | null
  output: number | null
  cached: number | null
  usd: number | null
}
export type Request = {
  prompt: string
  context: string
  conversation: Exchange[]
  shell: string
  agent: Agent | null
  provider: Provider | null
  model: string | null
  strategy: Strategy
  review: boolean
}
export type ProjectFile = { path: string; content: string }
export type Project = { files: ProjectFile[]; summary: string }
export type AgentEvent =
  | { kind: 'project'; project: Project }
  | { kind: 'start'; index: number; step: Step }
  | { kind: 'text'; delta: string }
  | { kind: 'whole'; text: string }
  | {
      kind: 'finish'
      task: number | null
      status: Status
      duration: number
      usage: Usage
      model: string
      error: string | null
    }
  | { kind: 'notice'; message: string }
  | { kind: 'progress'; message: string }
  | { kind: 'end' }
export type Recent = {
  origin: 'local' | 'terminal' | 'nexo'
  started: number
  agent: Agent
  provider: Provider
  model: string
  duration: number
  status: Status | 'running'
  usage: Usage
}
export type Stats = {
  rated: number
  helpful: number
  calls: number
  running: number
  ok: number
  errors: number
  cancelled: number
  measured: number
  tokens: number
  input: number
  output: number
  cached: number
  cacheMeasured: number
  usd: number
  billed: number
  timed: number
  meanMs: number
  p95Ms: number
}
export type Group = { name: string; provider: Provider | ''; stats: Stats }
export type Report = {
  external: number
  tasks: number
  summary: Stats
  models: Group[]
  providers: Group[]
  agents: Group[]
  days: Group[]
  recent: Recent[]
}
export type Settings = {
  /** `auto` follows Windows. */
  language: 'auto' | 'es' | 'en'
  fontSize: number
  screenReader: boolean
  panel: boolean
  strategy: Strategy
  provider: Provider | null
  shell: string
  startupFolder: string
  renderer: 'auto' | 'dom'
  scrollback: number
  welcome: boolean
  cursor: 'block' | 'bar' | 'underline'
  confirmClose: boolean
  restore: boolean
  updates: boolean
  copyOnSelect: boolean
  closeQuotes: boolean
  tabs: 'top' | 'side'
  notify: boolean
  /** Permissions of Claude Code in tasks from other applications. */
  orderMode: 'manual' | 'auto'
  bridgeAsked: boolean
}
/** `external` belongs to another installation of Puente. `blocked` cannot be changed safely. */
export type BridgeLink = 'on' | 'off' | 'external' | 'blocked'
export type BridgeAgent = { provider: Provider; link: BridgeLink; problem: string | null }
export type CommandBlock = { command: string; cwd: string; duration: number; error: boolean }
export type Page = 'terminal' | 'agents' | 'compare' | 'analytics' | 'settings'
export type Order = { id: string; agent: string; folder: string; file: string }
