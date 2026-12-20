# Nexo Terminal

Terminal de escritorio para Windows con un motor en Rust, cinco agentes y estadísticas locales de uso. La terminal funciona sin conexión y sin iniciar sesión. El asistente usa los proveedores que tengas configurados en el equipo.

![Pantalla de inicio de Nexo](docs/capturas/terminal.png)

## Empezar

1. Elige el paquete para **ARM64** o **x64**, extrae el ZIP y abre `Nexo.exe`. Se necesita Windows con ConPTY y WebView2 Runtime. El paquete es portátil y carece de firma de código.
2. Escribe una orden en PowerShell. Con `Ctrl + Mayús + H` puedes revisar los bloques recientes. Si una orden falla, **Diagnosticar** abre una vista editable de lo que se adjuntará.
3. En **Agentes → Probar asignación** puedes probar el selector sin enviar la pregunta a un proveedor. Incluso si no hay modelos instalados, Nexo te propone el especialista y el nivel de capacidad. Por ejemplo, prueba con *Revisa este cambio de Rust y busca regresiones*.
4. Abre **Ajustes** para comprobar los modelos detectados. En **Terminal → Asistente**, revisa la propuesta antes de pulsar Intro. El selector permite elegir otro especialista, fijar un modelo o pedir una segunda opinión.
5. En **Analíticas**, haz clic en un modelo, agente o proveedor para ver su desglose. La actividad empieza vacía en una instalación nueva.

Los paquetes se generan en `release/`. Este repositorio conserva el código, la configuración, las pruebas y el proceso de compilación. Los binarios generados no se incluyen en el historial de Git.

### Proveedores

| Proveedor | Requisito | Detección |
|---|---|---|
| [Codex](https://developers.openai.com/codex/noninteractive/) | `codex.exe` con sesión iniciada | Catálogo visible de `models_cache.json`. Si falta, se usa la selección predeterminada de la CLI |
| [Claude Code](https://code.claude.com/docs/en/cli-reference) | `claude.exe` con sesión iniciada | Alias Haiku, Sonnet y Opus |
| [Ollama](https://docs.ollama.com/api/chat) | Servicio local y un modelo descargado por el usuario | Consulta [`/api/tags`](https://docs.ollama.com/api/tags) en `127.0.0.1:11434` y comprueba la capacidad `completion` en [`/api/show`](https://docs.ollama.com/api-reference/show-model-details) |

La detección verifica ejecutables y catálogos. Los permisos, la disponibilidad y los límites de cada cuenta se comprueban al usar el servicio. Una llamada puede consumir cuota o tener coste. Nexo no instala la CLI ni incluye pesos de modelos o claves. Para usar exclusivamente Ollama, elige **Solo Ollama** en Ajustes. Este límite también se aplica al revisor. Si el proveedor permitido no tiene modelos, el envío se detiene.

La integración local necesita una versión de Ollama que comunique las capacidades. Se descartan los nombres duplicados, los modelos identificados como remotos y los que solo generan vectores. La consulta de capacidades usa exclusivamente el nombre del modelo y se repite antes de enviar el texto. La detección tiene un tiempo limitado. Si Ollama estaba ocupado al arrancar, pulsa **Detectar de nuevo**.

### Agentes y selección

| Agente | Cuándo se propone |
|---|---|
| Terminal | Buscar una orden, consultar permisos o entender opciones |
| Código | Implementar una función, un script o una prueba |
| Diagnóstico | Identificar la causa de un fallo y comprobar una corrección |
| Revisión | Revisar cambios, detectar regresiones y valorar riesgos |
| Planificación | Diseñar una arquitectura o preparar una migración |

El selector clasifica en Rust el mensaje actual con reglas ponderadas en español e inglés. En una continuación breve como «¿Y en Windows?» puede recuperar la intención de una pregunta anterior del usuario. El contenido de las respuestas y de los adjuntos no determina el agente. La longitud del contexto puede elevar el nivel de capacidad. **Rápido** favorece modelos ligeros, **Equilibrado** toma en cuenta la complejidad y **Preciso** favorece modelos de mayor capacidad. Se estima el nivel de cada modelo a partir del catálogo, el alias, el número de parámetros o, en su defecto, el tamaño en disco. La asignación es una heurística que se puede corregir manualmente.

Con cinco llamadas válidas por agente y modelo solicitado en los últimos 30 días, se tienen en cuenta la duración y la proporción de errores. Si existen tres votos o más dentro de esas llamadas, también influyen las valoraciones de utilidad. Puedes cambiar o retirar tu voto. Las cancelaciones quedan fuera de ese cálculo. La elección manual tiene prioridad.

**Segunda opinión** hace dos llamadas secuenciales. El revisor recibe la tarea, el contexto y el primer borrador. Si la primera tarea es una revisión, el segundo agente es Código. El modo automático favorece la diversidad de proveedores cuando hay alternativas comparables. Al fijar un modelo se usa en los dos pasos. Se muestra una confirmación con los destinos. Un fallo detiene la cadena y puedes recuperar la pregunta. El límite es de cuatro minutos por paso.

![Prueba local de asignación de agente y modelo](docs/capturas/agentes.png)

### Conversación y privacidad

- El asistente trabaja con texto. No controla la sesión interactiva ni recibe automáticamente el directorio, los archivos o la salida de la consola. **Insertar** deja una sola línea pendiente en la sesión activa. Comprueba el contenido antes de pulsar Intro.
- Puedes adjuntar una selección, el último bloque, la pantalla visible o texto pegado. El editor permite eliminar datos sensibles. Límites en UTF-8 de 16 KiB por tarea y 32 KiB por adjunto.
- Se incluyen hasta seis intercambios recientes completos, con un máximo de 32 KiB. Al cambiar de proveedor con historial se pide confirmación. **Nueva conversación** descarta los turnos, vuelve al modo automático y conserva las preferencias generales.
- Los procesos de Codex y Claude reciben la consulta por la entrada estándar en una carpeta temporal. Se solicitan modos sin persistencia y con herramientas restringidas. Las CLI se ejecutan con la cuenta del usuario. Estas medidas no constituyen una máquina virtual. Los proveedores pueden añadir sus instrucciones de sistema y las directivas de administración de la organización.
- Para evitar incorporar el contexto de otros proyectos, Nexo pide a Codex que excluya el catálogo de habilidades y las instrucciones del proyecto. Si hay `AGENTS.md` o `AGENTS.override.md` global, crea un perfil temporal dentro de `CODEX_HOME`. Si la sesión de la CLI está en un archivo, la referencia mediante un enlace simbólico local que se elimina con el perfil. Nexo no lee ni copia las credenciales. Si Windows no permite crear el enlace se cancela el envío. El modo de autenticación basado exclusivamente en el almacén de credenciales del sistema no se ha verificado con este perfil.
- A Claude Code se le pide el modo restringido, sin herramientas ni servidores MCP externos, con las [instrucciones de proyecto](https://code.claude.com/docs/en/memory) en `managed-only` y la [memoria automática desactivada](https://code.claude.com/docs/en/env-vars). Los ajustes se aplican solo al proceso de esa llamada.
- Nexo mantiene en memoria la conversación y hasta 80 bloques de PowerShell por panel. Si la salida es extensa, guarda un extracto final señalado como parcial. El intérprete, el sistema operativo y los servicios externos pueden conservar sus propios historiales.
- Las preferencias se almacenan en el perfil local de WebView2. La base SQLite de Nexo se guarda en `%LOCALAPPDATA%\com.agenciarse.nexo\usage.sqlite3`. Contiene identificadores, fechas, agente, proveedor, modelo, estado, duración, consumo y votos. Las preguntas, las respuestas y la salida de la consola no forman parte del esquema.
- El botón **Borrar métricas** elimina también las valoraciones y reinicia el historial de selección. Los CSV exportados en Descargas se gestionan por separado.

### Analíticas

Puedes consultar los últimos 7, 30 o 90 días del calendario local. La gráfica alterna llamadas, tokens, tiempo medio y coste comunicado. Las flechas izquierda y derecha cambian de fecha. La clasificación se puede ordenar por llamadas, tokens, menor tiempo medio, errores, coste comunicado o proporción de respuestas útiles. Las cifras ausentes se colocan al final. Las barras expresan el peso en el total de la métrica elegida, salvo en las valoraciones, que representan la proporción de votos positivos, y los tiempos, que se comparan con el mayor tiempo medio. El detalle incluye tiempos, errores, cancelaciones, tokens de entrada, salida y caché, coste y valoraciones. El CSV agrupa por proveedor y modelo, con separador de punto y coma.

Una tarea puede agrupar dos llamadas. La media y el percentil 95 usan solo llamadas completadas. Los datos ausentes se indican con una raya o una celda vacía. Nexo suma el coste que informa la CLI, que puede diferir de la factura o de una suscripción. Los tokens en caché se incluyen una sola vez. Las cifras se refieren a solicitudes hechas desde esta aplicación.

![Analíticas de Nexo con datos sintéticos](docs/capturas/analiticas.png)

*La captura utiliza una base aislada con datos sintéticos para ilustrar el panel.*

## Terminal y atajos

PowerShell y PowerShell 7 admiten bloques de comandos. Se inician sin perfil, con un prompt ligero que indica carpeta, resultado y duración. CMD y Git Bash funcionan como consolas interactivas. WSL requiere una distribución lista para usarse. Nexo permite hasta 16 sesiones simultáneas y dos paneles por pestaña.

[Ver una orden de PowerShell con su duración, resultado y salida](docs/capturas/bloques.png)

| Atajo | Acción |
|---|---|
| Ctrl + K o Ctrl + Mayús + P | Paleta de acciones |
| Ctrl + Mayús + T | Abrir pestaña |
| Ctrl + Tab o Ctrl + Mayús + Tab | Cambiar de pestaña |
| Ctrl + Mayús + D | Dividir el panel |
| Ctrl + Mayús + W | Cerrar el panel activo |
| Ctrl + Mayús + H | Bloques de comandos |
| Ctrl + Mayús + F | Buscar en la sesión |
| Ctrl + Mayús + C o V | Copiar o pegar |
| Ctrl + Mayús + L | Limpiar consola y bloques |
| Ctrl + Mayús + A | Mostrar u ocultar el asistente |
| Ctrl + coma | Ajustes |
| Ctrl + signo más, menos o cero | Ampliar, reducir o restaurar el tamaño de letra |
| Mayús + Intro | Nueva línea en el asistente |

`Ctrl + C` queda disponible para el intérprete. Al pegar texto multilínea o con caracteres de control se solicita confirmación. En Ajustes puedes configurar el intérprete, la carpeta inicial, el cursor, el número de líneas, el modo de lector de pantalla y el renderizado.

## Desarrollo

El motor en Rust se ocupa de ConPTY, el control de flujo, la selección, los procesos de agentes, la comunicación con Ollama y la base de uso. Tauri 2 aloja una interfaz local en TypeScript. xterm.js utiliza WebGL cuando está disponible y puede cambiar al DOM. Fuentes, iconos y estilos se empaquetan localmente.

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

El empaquetador verifica la arquitectura PE, la versión y los hashes del contenido del ZIP. Cada paquete contiene `Nexo.exe`, `LEEME.txt`, `LICENCIAS.txt` y `SHA256SUMS.txt`. Los hashes de los ZIP se escriben en `release/SHA256SUMS.txt`.

### Verificación

```powershell
npm.cmd run build
npm.cmd run format:check
npm.cmd test
cargo test --locked --all-targets --features desktop -- --test-threads=2
cargo clippy --locked --all-targets --features desktop -- -D warnings
```

Las pruebas de agentes usan procesos locales y respuestas de protocolo controladas. No necesitan una suscripción. Véanse la [guía de pruebas](docs/PRUEBAS.md) y las [mediciones de rendimiento](docs/RENDIMIENTO.md).
