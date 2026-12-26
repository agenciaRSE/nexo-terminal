# Nexo Terminal

**English** · [Español](README.es.md)

A Windows desktop terminal built for working with AI agents. It opens Claude Code, Codex, Antigravity and other clients in tabs, tells you when they finish or are waiting for an answer, compares models on the same task and measures usage on your own computer.

The engine is written in Rust and the interface in TypeScript on Tauri 2. The terminal works offline, with no account and no telemetry, and it updates itself when a new version is published.

> **The interface is in Spanish only for now.** This page gives the Spanish label in bold and its meaning in brackets wherever you need to find something on screen.

At [agenciarse.com](https://agenciarse.com/en/custom-software/nexo-terminal/) we explain why we left Warp and how we built it.

![Nexo terminal with the assistant on the right](docs/capturas/terminal.png)

## Contents

- [What it does](#what-it-does)
- [Requirements](#requirements)
- [Installation](#installation)
- [Getting started](#getting-started)
- [Supported providers](#supported-providers)
- [Privacy and security](#privacy-and-security)
- [Advanced configuration](#advanced-configuration)
- [Architecture](#architecture)
- [Development](#development)
- [Known limitations](#known-limitations)
- [Documentation](#documentation)
- [License](#license)

## What it does

### Terminal

- **PowerShell, PowerShell 7, CMD, Git Bash and WSL**, with up to 16 sessions and two panes per tab.
- **Command blocks** in PowerShell, with folder, duration, result and output. If a command fails, **Diagnosticar** (Diagnose) prepares the question and you can edit it before sending it.
- **Tabs along the top or in a sidebar.** Drag to reorder them. They show the name of the agent's session.
- **Reopens where you left off.** Tabs, panes and folders come back. Claude Code, Codex and Antigravity resume their conversation without sending any message.
- **Tabs in the same folder.** A new tab or pane opens where the selected session is, so you can work in parallel on the same project.
- **Agents on right-click.** Right-click the terminal to see the installed agents. Pick one with the arrow keys and press Enter, without typing its name.
- **New project** from the bottom bar: type the name and Nexo creates the folder and opens it in a tab.
- **Recent folders** with `Ctrl + Shift + O` or from the bottom bar, with search. If PowerShell is idle, it uses the same tab. If an agent or another command is running, it opens a new one.
- **Comfortable editing.** Automatic closing quotes in PowerShell, word selection, line breaks with Shift + Enter, images with Ctrl + V in compatible agents and links with Ctrl + click.
- **Paste review** when the text has several lines or control characters.

![Command blocks showing one successful command and one that failed](docs/capturas/bloques.png)

### Agents that talk to each other

Nexo includes [Puente](https://github.com/agenciaRSE/agent-bridge), a local mailbox that lets Claude Code, Codex, Antigravity, OpenCode and Kimi Code send each other messages and reserve files when they work in the same folder. Nexo offers it the first time, with the agents it detects already ticked, and touches nothing until you click **Activar** (Turn on). In **Ajustes → Comunicación entre agentes** (Settings → Communication between agents) you can turn it on or off as a whole or per agent. It does not need Python or any other program.

### Agent alerts

A tab turns green when the agent finishes, red if the turn fails and amber when it is waiting for your answer. If the tab is not in view, Nexo shows a card or a Windows notification that opens that session.

### Assistant with five specialists

Terminal, Code, Diagnosis, Review and Planning. Nexo suggests the specialist and the model for each task, and you can change them before sending. **Segunda opinión** (Second opinion) asks another agent to review the draft. The assistant does not control the console or read your files: it only receives what you type or attach.

![Choosing an agent and a model](docs/capturas/agentes.png)

### Compare models

Send the same task to between two and four independent sessions, and extend it to up to eight versions. You can view the resulting web pages at desktop or mobile size, compare the same file with the differences highlighted and continue an answer that was cut off. Results are saved in `Documents\Nexo\Comparaciones`.

![Two versions of a page in the preview](docs/capturas/comparar.png)

### Local analytics

Calls, tokens, times, errors and reported cost, by model, agent or provider. It brings together Nexo's own activity and the histories other applications keep in your Windows profile. You can export it to CSV.

![Analytics with synthetic data](docs/capturas/analiticas.png)

*The Compare and Analytics screenshots use simulated models and test data.*

## Requirements

- Windows 11, on ARM64 or x64. Windows 10 has not been tested.
- [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), which already comes with Windows 11.
- Agents and models are optional. Nexo does not install clients, download models or include subscriptions.

Development is done on Windows 11 ARM64. The x64 build has been tested under emulation and still has to be checked on a physical x64 computer.

## Installation

Nexo is a portable application, with no installer.

1. Download the **ARM64** or **x64** ZIP from [Releases](https://github.com/agenciaRSE/nexo-terminal/releases/latest). If you are not sure which one you need, look in Windows under **Settings → System → About → System type**.
2. Extract it to a folder of your user and open `Nexo.exe`.

The executable is not code-signed, so Windows may show a warning when you open it. You can check the download with `Get-FileHash` and the `SHA256SUMS.txt` file of the same version.

### Build from source

With the tools listed in [Development](#development) installed:

```powershell
git clone https://github.com/agenciaRSE/nexo-terminal.git
cd nexo-terminal
npm.cmd ci
npm.cmd run release
npm.cmd run package
```

The ZIP is left in `release\`. The packager stops if the executable contains the path of your home folder. To avoid that, first set `RUSTFLAGS` with `--remap-path-prefix=$env:USERPROFILE=~`.

## Getting started

1. Open `Nexo.exe` and type a command. **Ctrl + K** shows every action.
2. Start your agent as usual, for example with `claude` or `codex`. The tab takes the name of the session.
3. In **Ajustes** (Settings), check which providers Nexo has detected and what is left to set up.
4. In **Agentes → Probar asignación** (Agents → Test assignment) you can see which specialist and model it would choose, without sending anything.
5. In **Comparar** (Compare), write a task and choose the models. Each session may use up quota from your account.

| Shortcut | Action |
|---|---|
| Ctrl + K | Action palette |
| Ctrl + Shift + T | Open a tab |
| Ctrl + Tab | Switch tabs |
| Ctrl + Shift + D | Split the pane |
| Ctrl + Shift + B | Tabs along the top or in the sidebar |
| Ctrl + Shift + H | Command blocks |
| Ctrl + Shift + F | Search the session |
| Ctrl + Shift + A | Show or hide the assistant |
| Ctrl + W | Close the tab |
| Ctrl + comma | Settings |

The full list is in the [manual](docs/MANUAL.md#terminal-y-atajos) (in Spanish).

## Supported providers

| Provider | What it needs |
|---|---|
| Claude Code | `claude.exe`, signed in |
| Codex | `codex.exe`, signed in |
| Antigravity | `agy.exe` |
| OpenCode | Native executable or npm installation |
| Kimi Code | Node.js client with a provider configured |
| DeepSeek Harness | `dsh.exe` or the desktop application |
| Warp | Oz or Warp, with a profile without permissions set in `NEXO_WARP_PROFILE` |
| Ollama | Local service with a downloaded model |
| Local models | GGUF files with `llama-server.exe`, or a chat server compatible with the OpenAI API |

Any other console program also works in a normal tab. Detection details are in the [manual](docs/MANUAL.md#proveedores-y-modelos) (in Spanish).

## Privacy and security

- **No telemetry.** Nexo sends no metrics and asks for no account. Assistant and Compare requests go to the provider you choose, with your own session and under its terms.
- **Signed updates.** Nexo checks the GitHub releases when it opens and every 6 hours, and only installs what carries the project's signature. GitHub sees the IP address, as in any download. You can turn it off in **Ajustes** (Settings), and it never restarts without asking.
- **No credentials.** Nexo does not read or copy the clients' keys.
- **Metrics without content.** The local database stores dates, model, duration, usage and votes. It does not include questions, answers or console output.
- **Histories from other applications.** Analytics reads them in read-only mode and keeps the figures in memory.
- **Your agents' configuration.** Nexo only changes it if you turn on Puente. It makes a copy first, adds its entry and, when you turn it off, removes only what it added. Messages between agents are kept in a local database, unencrypted, and are deleted after 30 days.
- **Comparisons on disk.** The task, the attachment and the results of Compare are saved, in your Documents folder, until you delete them.
- **Isolated preview.** Pages generated by a model run in a frame with no access to Nexo or your files, although they can load resources over HTTPS. Review the code before opening it elsewhere.
- **External requests.** Another application of your user can ask for an agent to be opened in a folder with a text. It does not accept commands, and the agent starts with permissions in manual mode. In **Ajustes** (Settings) you can choose automatic mode for Claude Code.

| File in `%LOCALAPPDATA%\com.agenciarse.nexo` | Content |
|---|---|
| `usage.sqlite3` | Usage metrics. Emptied with **Borrar métricas** (Delete metrics) |
| `sessions.json` | Open tabs: shell, folder and conversation identifier |
| `window.json` | Window size and position |
| `EBWebView` | Local WebView2 profile, with preferences and the last 30 folders |
| `nexo.log` | Starts, exits and internal failures, without commands or output |

With Puente turned on, `%LOCALAPPDATA%\Puente` contains the program and the configuration copies (`nexo`) and the mailbox (`state`).

Nexo asks each client for a mode without tools, or read-only, for its own requests, but it is not a virtual machine. The commands you type in the terminal, and the agents you open in it, act with your user's permissions. More in [Conversation and privacy](docs/MANUAL.md#conversación-y-privacidad) (in Spanish).

## Advanced configuration

Almost everything is changed in **Ajustes** (Settings). These environment variables are optional and are read when Nexo opens:

| Variable | Use |
|---|---|
| `NEXO_GGUF_DIR` | Additional folders with GGUF files, separated by `;` |
| `NEXO_LOCAL_PORTS` | Additional ports of local servers, separated by commas |
| `NEXO_WARP_PROFILE` | Warp profile without access to files, commands or MCP |
| `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `KIMI_CODE_HOME` | Respected if you already use them with those clients |

## Architecture

```text
ui/  TypeScript and xterm.js  ──  Tauri 2 (WebView2)  ──  src/  Rust
                                                          ├─ ConPTY and shells
                                                          ├─ agents, models and processes
                                                          ├─ history reading
                                                          └─ SQLite
```

| Path | Content |
|---|---|
| `src/terminal.rs`, `src/outbox.rs` | ConPTY sessions, flow control and lossless output delivery |
| `src/router.rs` | Choice of specialist and model with weighted rules, in Spanish and English |
| `src/agents.rs`, `src/agents/` | Assistant, second opinion and comparisons |
| `src/providers/` | Detection of clients, GGUF models, local servers and Ollama |
| `src/live/` | History reading and status of running agents |
| `src/analytics.rs` | Local database and metric calculation |
| `src/updater.rs`, `src/update.rs` | Download, signature and installation of new versions, and restart |
| `src/bridge/`, `puente/` | Connection between the agents and Puente, and the program shipped inside `Nexo.exe` |
| `src/preview.rs`, `src/library.rs` | Isolated preview and saved comparisons |
| `ui/` | Interface, with no framework |
| `tests/`, `qa/` | Rust and interface tests, with a simulated provider |
| `examples/` | Latency, throughput and selection measurements |

xterm.js draws with WebGL when it is available and falls back to the DOM when it is not. Fonts, icons and styles are bundled with the application.

## Development

You need Windows with the Visual C++ build tools, the Windows SDK, stable Rust with the MSVC target, Node.js 24 or later, npm and WebView2. The interface tests use the TypeScript support built into Node. The tests with real processes use Windows. Run the following commands from the root in a developer console.

```powershell
npm.cmd ci
npm.cmd run desktop
```

To build the optimised executable and the ZIP for the native Windows architecture, with `tar.exe` available and the licences of the Rust distribution installed, run:

```powershell
npm.cmd run release
npm.cmd run package
```

To build for another architecture, set up the matching Rust target and MSVC tools. For example, on an ARM64 computer with the x64 libraries installed, you can produce the second build like this:

```powershell
npm.cmd run build
cargo build --release --locked --features desktop --bin nexo --target x86_64-pc-windows-msvc
npm.cmd run package -- x64
```

The packager checks the PE architecture, the version and the hashes of the ZIP contents. Each package contains `Nexo.exe`, `LEEME.txt`, `LICENCIA.txt`, `LICENCIAS.txt` and `SHA256SUMS.txt`. The hashes of the ZIPs are written to `release/SHA256SUMS.txt`.

### Publishing a version

With both ZIPs packaged, `npm.cmd run sign` creates `nexo-update.json` and its signature. It needs the project's private key, which is not in the repository. Installed copies update when the `vX.Y.Z` release is marked as the latest and contains both ZIPs, `SHA256SUMS.txt`, `nexo-update.json` and `nexo-update.json.sig`. If you maintain your own copy, change the address in `src/updater.rs` and create your key with `node scripts/sign.mjs --new-key`, after deleting `src/update-key.bin`.

### Checks

```powershell
npm.cmd run build
npm.cmd run format:check
npm.cmd test
cargo test --locked --all-targets --features desktop -- --test-threads=2
cargo clippy --locked --all-targets --features desktop -- -D warnings
cargo test --locked --package puente
```

The agent tests use local processes and controlled protocol responses. They do not need a subscription. See the [testing guide](docs/PRUEBAS.md) and the [performance measurements](docs/RENDIMIENTO.md) (both in Spanish).

## Known limitations

- It only works on Windows, and the interface is only in Spanish.
- The executable has no Windows code signature. Updates are checked with the project's key.
- Command blocks and folder tracking require PowerShell. CMD, Git Bash and WSL work as normal consoles.
- Reopening Nexo does not bring back earlier output or running processes.
- Analytics depends on the files each client saves. A change of format may leave data unread until Nexo is updated.
- The cost is the one each client reports and may differ from the invoice.
- With Puente, only Claude Code wakes up by itself when it receives a message. The other agents see it on their next turn or when they check the mailbox.
- Compare works with text. It does not generate images or video.

## Documentation

In Spanish:

- [Full manual](docs/MANUAL.md)
- [Testing guide and log by version](docs/PRUEBAS.md)
- [Performance measurements](docs/RENDIMIENTO.md)
- [Dependency notices](docs/licencias/README.md)

## License

[MIT](LICENSE). Third-party components keep their own licences, collected in `LICENCIAS.txt` inside each package.

Nexo is an independent project, not affiliated with the providers mentioned. Their names and trademarks belong to their owners.
