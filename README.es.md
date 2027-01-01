# Nexo Terminal

[English](README.md) · **Español**

Terminal de escritorio para Windows pensada para trabajar con agentes de IA. Abre Claude Code, Codex, Antigravity y otros clientes en pestañas, te avisa cuando terminan o esperan respuesta, compara modelos con la misma tarea y mide el uso en tu propio equipo.

El motor está escrito en Rust y la interfaz en TypeScript sobre Tauri 2. La terminal funciona sin conexión, sin cuenta y sin telemetría, y se actualiza sola cuando se publica una versión. La interfaz está en español y en inglés: sigue el idioma de Windows y se cambia en **Ajustes → Idioma**.

En [agenciarse.com](https://agenciarse.com/software-a-medida/nexo-terminal/) contamos por qué dejamos Warp y cómo la hicimos ([in English](https://agenciarse.com/en/custom-software/nexo-terminal/)).

![Terminal de Nexo con el asistente a la derecha](docs/capturas/terminal.png)

## Índice

- [Qué hace](#qué-hace)
- [Requisitos](#requisitos)
- [Instalación](#instalación)
- [Primeros pasos](#primeros-pasos)
- [Proveedores compatibles](#proveedores-compatibles)
- [Privacidad y seguridad](#privacidad-y-seguridad)
- [Configuración avanzada](#configuración-avanzada)
- [Arquitectura](#arquitectura)
- [Desarrollo](#desarrollo)
- [Limitaciones conocidas](#limitaciones-conocidas)
- [Documentación](#documentación)
- [Licencia](#licencia)

## Qué hace

### Terminal

- **PowerShell, PowerShell 7, CMD, Git Bash y WSL**, con hasta 16 sesiones y dos paneles por pestaña.
- **Bloques de comandos** en PowerShell, con carpeta, duración, resultado y salida. Si una orden falla, **Diagnosticar** prepara la consulta y puedes editarla antes de enviarla.
- **Pestañas arriba o en una barra lateral**, que se reordenan arrastrando y muestran el nombre de la sesión del agente.
- **Reapertura al iniciar.** Vuelven las pestañas, los paneles y las carpetas. Claude Code, Codex y Antigravity retoman su conversación sin enviar mensajes.
- **Pestañas en la misma carpeta.** Una pestaña o un panel nuevos se abren donde está la sesión seleccionada, para trabajar en paralelo en el mismo proyecto.
- **Agentes con el botón derecho.** Un clic derecho en la terminal muestra los agentes instalados. Elige con las flechas y pulsa Intro, sin escribir su nombre.
- **Nuevo proyecto** desde la barra inferior: escribe el nombre y Nexo crea la carpeta y la abre en una pestaña.
- **Carpetas recientes** con `Ctrl + Mayús + O` o desde la barra inferior, con buscador. Si PowerShell está libre actúa en la misma pestaña. Si hay un agente u otra orden en marcha, abre una nueva.
- **Edición cómoda.** Cierre automático de comillas en PowerShell, selección por palabras, saltos de línea con Mayús + Intro, imágenes con Ctrl + V en los agentes compatibles y enlaces con Ctrl + clic o el botón central.
- **Revisión del pegado** cuando el texto lleva varias líneas o caracteres de control.

![Bloques de comandos con una orden correcta y otra fallida](docs/capturas/bloques.png)

### Agentes que se comunican entre sí

Nexo incluye [Puente](https://github.com/agenciaRSE/agent-bridge), un buzón local para que Claude Code, Codex, Antigravity, OpenCode y Kimi Code se envíen mensajes y reserven archivos cuando trabajan en la misma carpeta. Nexo lo ofrece la primera vez, con los agentes que detecta ya marcados, y no toca nada hasta que pulsas **Activar**. En **Ajustes → Comunicación entre agentes** se activa o desactiva entero o por agente. No necesita Python ni otro programa.

### Avisos de los agentes

Una pestaña se marca en verde cuando el agente termina, en rojo si el turno falla y en ámbar cuando espera tu respuesta. Si no la tienes a la vista, Nexo muestra una tarjeta o una notificación de Windows que abre esa sesión.

### Asistente con cinco especialistas

Terminal, Código, Diagnóstico, Revisión y Planificación. Nexo propone el especialista y el modelo según la tarea, y puedes cambiarlos antes de enviar. **Segunda opinión** pide a otro agente que revise el borrador. El asistente no controla la consola ni lee tus archivos: solo recibe lo que escribes o adjuntas.

![Selección de agente y modelo](docs/capturas/agentes.png)

### Comparar modelos

Envía la misma tarea a entre dos y cuatro sesiones independientes y amplía hasta ocho versiones. Puedes ver las páginas web resultantes en tamaño de escritorio o móvil, comparar el mismo archivo con las diferencias resaltadas y continuar una respuesta cortada. Los resultados se guardan en `Documentos\Nexo\Comparaciones`.

![Dos versiones de una página en vista previa](docs/capturas/comparar.png)

### Analíticas locales

Llamadas, tokens, tiempos, errores y coste comunicado, por modelo, agente o proveedor. Reúne la actividad de Nexo y los historiales que otras aplicaciones guardan en tu perfil de Windows. Se puede exportar a CSV.

![Analíticas con datos sintéticos](docs/capturas/analiticas.png)

*Las capturas de Comparar y Analíticas usan modelos simulados y datos de prueba.*

## Requisitos

- Windows 11, en ARM64 o x64. Windows 10 no se ha probado.
- [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), que ya viene con Windows 11.
- Los agentes y modelos son opcionales. Nexo no instala clientes, no descarga modelos y no incluye suscripciones.

El desarrollo se hace en Windows 11 ARM64. La edición x64 se ha probado bajo emulación y falta comprobarla en un equipo x64 físico.

## Instalación

Nexo es una aplicación portátil, sin instalador.

1. Descarga el ZIP de **ARM64** o **x64** desde [Releases](https://github.com/agenciaRSE/nexo-terminal/releases/latest). Si no sabes cuál es el tuyo, míralo en **Configuración → Sistema → Información → Tipo de sistema**.
2. Extrae el contenido en una carpeta de tu usuario y abre `Nexo.exe`.

El ejecutable no lleva firma de código, así que Windows puede mostrar un aviso al abrirlo. Puedes comprobar la descarga con `Get-FileHash` y el archivo `SHA256SUMS.txt` de la misma versión.

### Compilar desde el código

Con las herramientas de [Desarrollo](#desarrollo) instaladas:

```powershell
git clone https://github.com/agenciaRSE/nexo-terminal.git
cd nexo-terminal
npm.cmd ci
npm.cmd run release
npm.cmd run package
```

El ZIP queda en `release\`. El empaquetador se detiene si el ejecutable contiene la ruta de tu carpeta personal. Para evitarlo, define antes `RUSTFLAGS` con `--remap-path-prefix=$env:USERPROFILE=~`.

## Primeros pasos

1. Abre `Nexo.exe` y escribe una orden. **Ctrl + K** muestra todas las acciones.
2. Inicia tu agente como siempre, por ejemplo con `claude` o `codex`. La pestaña tomará el nombre de la sesión.
3. En **Ajustes** comprueba qué proveedores ha detectado Nexo y qué falta por configurar.
4. En **Agentes → Probar asignación** puedes ver qué especialista y modelo elegiría, sin enviar nada.
5. En **Comparar**, escribe una tarea y elige los modelos. Cada sesión puede consumir cuota de tu cuenta.

| Atajo | Acción |
|---|---|
| Ctrl + K | Paleta de acciones |
| Ctrl + Mayús + T | Abrir pestaña |
| Ctrl + Tab | Cambiar de pestaña |
| Ctrl + Mayús + D | Dividir el panel |
| Ctrl + Mayús + B | Pestañas arriba o en la barra lateral |
| Ctrl + Mayús + H | Bloques de comandos |
| Ctrl + Mayús + F | Buscar en la sesión |
| Ctrl + Mayús + A | Mostrar u ocultar el asistente |
| Ctrl + W | Cerrar la pestaña |
| Ctrl + coma | Ajustes |

La lista completa está en el [manual](docs/MANUAL.md#terminal-y-atajos).

## Proveedores compatibles

| Proveedor | Qué necesita |
|---|---|
| Claude Code | `claude.exe` con sesión iniciada |
| Codex | `codex.exe` con sesión iniciada |
| Antigravity | `agy.exe` |
| OpenCode | Ejecutable nativo o instalación npm |
| Kimi Code | Cliente de Node.js con un proveedor configurado |
| DeepSeek Harness | `dsh.exe` o la aplicación de escritorio |
| Warp | Oz o Warp, con un perfil sin permisos indicado en `NEXO_WARP_PROFILE` |
| Ollama | Servicio local con un modelo descargado |
| Modelos locales | Archivos GGUF con `llama-server.exe`, o un servidor de chat compatible con la API de OpenAI |

Cualquier otro programa de consola funciona también en una pestaña normal. Los detalles de detección están en el [manual](docs/MANUAL.md#proveedores-y-modelos).

## Privacidad y seguridad

- **Sin telemetría.** Nexo no envía métricas ni pide una cuenta. Las consultas del asistente y de Comparar van al proveedor que eliges, con tu propia sesión y sus condiciones.
- **Actualizaciones firmadas.** Nexo consulta las releases de GitHub al abrirse y cada 6 horas, y solo instala lo que lleva la firma del proyecto. GitHub ve la dirección IP, como en cualquier descarga. Se desactiva en **Ajustes** y nunca reinicia sin preguntar.
- **Sin credenciales.** Nexo no lee ni copia las claves de los clientes.
- **Métricas sin contenido.** La base local guarda fechas, modelo, duración, consumo y votos. No incluye preguntas, respuestas ni salida de la consola.
- **Historiales de otras aplicaciones.** Analíticas los lee en modo de solo lectura y mantiene las cifras en memoria.
- **Configuración de tus agentes.** Nexo solo la cambia si activas Puente. Guarda antes una copia, añade su entrada y al desactivarlo quita solo lo suyo. Los mensajes entre agentes quedan en una base local, sin cifrar, y se borran a los 30 días.
- **Comparaciones en disco.** La tarea, el adjunto y los resultados de Comparar sí se guardan, en tu carpeta Documentos, hasta que los borres.
- **Vista previa aislada.** Las páginas generadas por un modelo se ejecutan en un marco sin acceso a Nexo ni a tus archivos, aunque pueden cargar recursos por HTTPS. Revisa el código antes de abrirlo fuera.
- **Encargos externos.** Otra aplicación de tu usuario puede pedir que se abra un agente en una carpeta con un texto. No admite órdenes y el agente arranca con los permisos en modo manual. En **Ajustes** puedes elegir el modo automático para Claude Code.

| Archivo en `%LOCALAPPDATA%\com.agenciarse.nexo` | Contenido |
|---|---|
| `usage.sqlite3` | Métricas de uso. Se vacía con **Borrar métricas** |
| `sessions.json` | Pestañas abiertas: intérprete, carpeta e identificador de conversación |
| `window.json` | Tamaño y posición de la ventana |
| `EBWebView` | Perfil local de WebView2, con las preferencias y las últimas 30 carpetas |
| `nexo.log` | Arranques, cierres y fallos internos, sin órdenes ni salida |

Con Puente activado, `%LOCALAPPDATA%\Puente` contiene el programa y las copias de configuración (`nexo`) y el buzón (`state`).

Nexo pide a cada cliente un modo sin herramientas o de solo lectura para sus consultas, pero no es una máquina virtual. Las órdenes que escribes en la terminal, y los agentes que abres en ella, actúan con los permisos de tu usuario. Más información en [Conversación y privacidad](docs/MANUAL.md#conversación-y-privacidad).

## Configuración avanzada

Casi todo se cambia en **Ajustes**. Estas variables de entorno son opcionales y se leen al abrir Nexo:

| Variable | Uso |
|---|---|
| `NEXO_GGUF_DIR` | Carpetas adicionales con archivos GGUF, separadas por `;` |
| `NEXO_LOCAL_PORTS` | Puertos adicionales de servidores locales, separados por comas |
| `NEXO_WARP_PROFILE` | Perfil de Warp sin acceso a archivos, órdenes ni MCP |
| `CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `KIMI_CODE_HOME` | Se respetan si ya las usas con esos clientes |

## Arquitectura

```text
ui/  TypeScript y xterm.js  ──  Tauri 2 (WebView2)  ──  src/  Rust
                                                        ├─ ConPTY e intérpretes
                                                        ├─ agentes, modelos y procesos
                                                        ├─ lectura de historiales
                                                        └─ SQLite
```

| Ruta | Contenido |
|---|---|
| `src/terminal.rs`, `src/outbox.rs` | Sesiones de ConPTY, control de flujo y entrega de la salida sin pérdidas |
| `src/router.rs` | Elección de especialista y modelo con reglas ponderadas, en español e inglés |
| `src/agents.rs`, `src/agents/` | Asistente, segunda opinión y comparaciones |
| `src/providers/` | Detección de clientes, modelos GGUF, servidores locales y Ollama |
| `src/live/` | Lectura de historiales y estado de los agentes en curso |
| `src/analytics.rs` | Base local y cálculo de las métricas |
| `src/updater.rs`, `src/update.rs` | Descarga, firma e instalación de versiones nuevas, y reinicio |
| `src/bridge/`, `puente/` | Conexión de los agentes con Puente, y el programa que va dentro de `Nexo.exe` |
| `src/preview.rs`, `src/library.rs` | Vista previa aislada y comparaciones guardadas |
| `ui/` | Interfaz, sin marco de trabajo |
| `tests/`, `qa/` | Pruebas de Rust y de interfaz, con un proveedor simulado |
| `examples/` | Mediciones de latencia, caudal y selección |

xterm.js dibuja con WebGL cuando está disponible y cambia al DOM si no lo está. Las fuentes, los iconos y los estilos se empaquetan con la aplicación.

## Desarrollo

Se necesita Windows con herramientas de compilación de Visual C++, Windows SDK, Rust estable con destino MSVC, Node.js 24 o posterior, npm y WebView2. Para ejecutar las pruebas de la interfaz se usa el soporte de TypeScript incluido en Node. Las pruebas de procesos reales usan Windows. Los comandos siguientes se ejecutan desde la raíz en una consola de desarrollo.

```powershell
npm.cmd ci
npm.cmd run desktop
```

Para construir el ejecutable optimizado y el ZIP de la arquitectura nativa de Windows, con `tar.exe` disponible y las licencias de la distribución de Rust instaladas, ejecuta lo siguiente.

```powershell
npm.cmd run release
npm.cmd run package
```

Al compilar para otra arquitectura, prepara el destino Rust y las herramientas MSVC correspondientes. Por ejemplo, en un equipo ARM64 con las bibliotecas x64 instaladas puedes generar la segunda edición así.

```powershell
npm.cmd run build
cargo build --release --locked --features desktop --bin nexo --target x86_64-pc-windows-msvc
npm.cmd run package -- x64
```

El empaquetador verifica la arquitectura PE, la versión y los hashes del contenido del ZIP. Cada paquete contiene `Nexo.exe`, `LEEME.txt`, `LICENCIA.txt`, `LICENCIAS.txt` y `SHA256SUMS.txt`. Los hashes de los ZIP se escriben en `release/SHA256SUMS.txt`.

### Publicar una versión

Con los dos ZIP empaquetados, `npm.cmd run sign` crea `nexo-update.json` y su firma. Necesita la clave privada del proyecto, que no está en el repositorio. Las copias instaladas se actualizan cuando la release `vX.Y.Z` queda marcada como la última y contiene los dos ZIP, `SHA256SUMS.txt`, `nexo-update.json` y `nexo-update.json.sig`. Quien mantenga una copia propia debe cambiar la dirección en `src/updater.rs` y crear su clave con `node scripts/sign.mjs --new-key`, después de borrar `src/update-key.bin`.

### Verificación

```powershell
npm.cmd run build
npm.cmd run format:check
npm.cmd test
cargo test --locked --all-targets --features desktop -- --test-threads=2
cargo clippy --locked --all-targets --features desktop -- -D warnings
cargo test --locked --package puente
```

Las pruebas de agentes usan procesos locales y respuestas de protocolo controladas. No necesitan una suscripción. Véanse la [guía de pruebas](docs/PRUEBAS.md) y las [mediciones de rendimiento](docs/RENDIMIENTO.md).

## Limitaciones conocidas

- Solo funciona en Windows. La interfaz está en español y en inglés, y cada agente mantiene el idioma de su propio cliente.
- El ejecutable no lleva firma de código de Windows. Las actualizaciones sí se comprueban con la clave del proyecto.
- Los bloques de comandos y el seguimiento de la carpeta requieren PowerShell. CMD, Git Bash y WSL funcionan como consolas normales.
- Al reabrir Nexo no se recuperan la salida anterior ni los procesos en marcha.
- Analíticas depende de los archivos que guarda cada cliente. Un cambio de formato puede dejar datos sin leer hasta actualizar Nexo.
- El coste es el que comunica cada cliente y puede diferir de la factura.
- Con Puente, solo Claude Code se reactiva solo al recibir un mensaje. Los demás agentes lo ven en su siguiente turno o al consultar el buzón.
- Comparar trabaja con texto. No genera imágenes ni vídeo.

## Documentación

- [Manual completo](docs/MANUAL.md)
- [Guía de pruebas y registro por versión](docs/PRUEBAS.md)
- [Mediciones de rendimiento](docs/RENDIMIENTO.md)
- [Avisos de dependencias](docs/licencias/README.md)

## Licencia

[MIT](LICENSE). Los componentes de terceros conservan sus propias licencias, recogidas en `LICENCIAS.txt` dentro de cada paquete.

Nexo es un proyecto independiente, sin relación con los proveedores mencionados. Sus nombres y marcas pertenecen a sus propietarios.
