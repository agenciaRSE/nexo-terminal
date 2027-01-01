# Manual de Nexo Terminal

Referencia completa de uso. Para una visión general, requisitos e instalación, consulta el [README](../README.es.md).

## Empezar

1. Elige el paquete para **ARM64** o **x64**, extrae el ZIP y abre `Nexo.exe`. Se necesita Windows con ConPTY y WebView2 Runtime. El paquete es portátil y carece de firma de código.
2. Escribe una orden en PowerShell. Con `Ctrl + Mayús + H` puedes revisar los bloques recientes. Si una orden falla, **Diagnosticar** abre una vista editable de lo que se adjuntará. Al seleccionar la ventana de Nexo en la vista Terminal, el teclado vuelve a la sesión activa.
3. En **Agentes → Probar asignación** puedes probar el selector sin enviar la pregunta a un proveedor. Incluso si no hay modelos instalados, Nexo te propone el especialista y el nivel de capacidad. Por ejemplo, prueba con *Revisa este cambio de Rust y busca regresiones*.
4. Abre **Ajustes** para comprobar los modelos detectados. En **Terminal → Asistente**, revisa la propuesta antes de pulsar Intro. El selector permite elegir otro especialista, fijar un modelo o pedir una segunda opinión.
5. En **Comparar**, escribe la tarea una vez y elige el agente, el proveedor y el modelo de cada sesión. Puedes comparar entre dos y cuatro respuestas o proyectos.
6. En **Analíticas**, haz clic en un modelo, agente o proveedor para ver su desglose. **Todo el equipo** recupera los turnos interactivos del historial local, incluso al abrir Nexo por primera vez.

La interfaz usa el idioma de Windows: español si Windows está en español e inglés en los demás casos. Para fijar uno, elígelo en **Ajustes → Idioma** y vuelve a abrir Nexo.

## Proveedores y modelos

Al arrancar, Nexo consulta en paralelo las instalaciones compatibles, los catálogos de las CLI y los servidores locales. En **Comparar → Sesiones** puedes cambiar de proveedor en cada fila. La cifra indica cuántas opciones puedes elegir. **Configurar** indica una instalación pendiente y explica qué falta. Pulsa **Detectar de nuevo** después de iniciar sesión, arrancar un servidor o conectar un disco con modelos. Si desaparece una elección manual, se conserva marcada para que elijas otra.

| Proveedor | Requisito | Detección |
|---|---|---|
| [Codex](https://developers.openai.com/codex/noninteractive/) | `codex.exe` con sesión iniciada | Catálogo visible de `models_cache.json`. Si falta, se usa la selección predeterminada de la CLI |
| [Claude Code](https://code.claude.com/docs/en/cli-reference) | `claude.exe` con sesión iniciada | Alias Haiku, Sonnet y Opus |
| [Antigravity](https://antigravity.google/docs/cli/headless/) | `agy.exe` | Modelos y niveles de esfuerzo de `agy models` |
| [OpenCode](https://opencode.ai/docs/permissions/) | Ejecutable nativo o instalación npm de Windows | Consulta `models`. Si conviven ambas versiones, da prioridad a `opencode2.exe` |
| [Kimi Code](https://moonshotai.github.io/kimi-code/en/reference/kimi-command) | Kimi Code de Node.js, incluida la instalación de `kimi2` | Alias de `[models]` en `~/.kimi-code/config.toml` o en `KIMI_CODE_HOME`. Con una instalación nueva inicia sesión en Kimi y vuelve a detectar |
| DeepSeek Harness | `dsh.exe` o la instalación de escritorio de Windows | Proveedor y modelo predeterminados del perfil `headless`. Comprueba el destino otra vez antes de enviar |
| [Warp](https://docs.warp.dev/agents/cli/oz-cli/) | Oz o Warp para Windows | Lee `model list`. Para enviar se debe indicar en `NEXO_WARP_PROFILE` el ID de un perfil de texto sin acceso a archivos, comandos ni MCP. Comprueba los permisos del perfil en Warp |
| Locales | Archivos GGUF con `llama-server.exe` o un servidor de chat compatible | Archivos descargados en este equipo y modelos de `/v1/models` en la interfaz local |
| [Ollama](https://docs.ollama.com/api/chat) | Servicio local y un modelo descargado por el usuario | Consulta [`/api/tags`](https://docs.ollama.com/api/tags) en `127.0.0.1:11434` y comprueba la capacidad `completion` en [`/api/show`](https://docs.ollama.com/api-reference/show-model-details) |

La detección consulta catálogos sin enviar la tarea. Las CLI pueden conectarse a sus servicios. Los permisos y la cuota de la cuenta se comprueban al usar el servicio. Nexo no instala software ni descarga modelos. En **Ajustes → Proveedor permitido** puedes limitar el asistente, la segunda opinión y todas las sesiones de Comparar a un proveedor concreto. Si no tiene modelos disponibles, el envío se detiene.

#### Modelos en el equipo

- **Archivos GGUF**. Nexo busca en `~/Models`, `~/Modelos`, `~/IA/Modelos`, `~/.lmstudio/models`, `~/.cache/lm-studio/models`, `~/Documents/DevIA/Modelos` y las carpetas de modelos de DevIA en `%LOCALAPPDATA%`. En discos locales y extraíbles comprueba también `X:\IA\Modelos`. Para añadir rutas absolutas, sepáralas con `;` en `NEXO_GGUF_DIR` y reinicia Nexo. La búsqueda tiene límites de profundidad, entradas y tiempo. Comprueba la cabecera y la presencia de todas las partes de los pesos divididos. La carga efectiva valida la compatibilidad con el motor y la memoria disponible.
- **Motor de GGUF**. Nexo utiliza `llama-server.exe` de llama.cpp en el `PATH`, el de `~/IA/llama.cpp` o el instalado por DevIA. Cada petición inicia un servidor temporal en `127.0.0.1` con un puerto y una clave exclusivos, sin interfaz web y en modo sin conexión. Se cierra al terminar o cancelar. Para limitar el consumo de memoria, Nexo carga un solo GGUF a la vez. Si junto a Muse Glimmer 1.5 está su archivo `dflash-…`, lo usa para generar más rápido. Si el motor no lo admite, carga el modelo sin él. La duración medida incluye la carga y la generación, y excluye la espera en cola.
- **Servidores ya abiertos**. Nexo busca la API de chat compatible con OpenAI en `127.0.0.1`, puertos 1234, 8080 y 9931, y en los puertos 18761 a 18766 si está instalado DevIA. Admite puertos adicionales separados por comas en `NEXO_LOCAL_PORTS`. Cada opción indica el puerto. Nexo vuelve a comprobar el identificador antes del envío y descarta entradas que anuncian ejecución remota o solo vectores. Un servidor local puede reenviar peticiones según su configuración. Para trabajar sin red elige un archivo GGUF.
- **Ollama**. Tiene su propio filtro **Solo Ollama**. Se exige una versión que comunique las capacidades de cada modelo. La consulta de capacidades usa exclusivamente el nombre y se repite antes de enviar el texto. Se descartan los duplicados y los modelos que se anuncian como remotos o sin generación de texto.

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

**Segunda opinión** hace dos llamadas secuenciales. El revisor recibe la tarea, el contexto y el primer borrador. Si la primera tarea es una revisión, el segundo agente es Código. El modo automático favorece la diversidad de proveedores cuando hay alternativas comparables. Al fijar un modelo se usa en los dos pasos. Se muestra una confirmación con los destinos. Un fallo detiene la cadena y puedes recuperar la pregunta. Cada paso admite cuatro minutos, con una ampliación a treinta para los GGUF, de los que hasta cuatro pueden emplearse en cargar el archivo.

![Prueba local de asignación de agente y modelo](capturas/agentes.png)

### Comparar proyectos o respuestas

Abre **Comparar** en la barra superior o búscalo en la paleta con **Ctrl + K**.

1. Elige **Proyecto** para obtener archivos de texto o **Respuesta** para comparar explicaciones, propuestas o revisiones.
2. Escribe una única tarea y, si hace falta, adjunta el contexto común. Por ejemplo, pide que creen una agenda en HTML, CSS y JavaScript, con filtros por fecha y guardado local.
3. En cada sesión elige **Agente**, **Proveedor** y **Modelo**. Para medir solo la diferencia entre modelos, usa el mismo agente en todas las sesiones. Para comparar especialistas puedes repetir modelo y cambiar el agente.
4. Pulsa **Comparar** o **Ctrl + Intro** y revisa los destinos. Cada sesión hace una llamada que puede consumir cuota. Nexo respeta el proveedor permitido en Ajustes y reserva todas las plazas antes del primer envío. El máximo de cuatro llamadas simultáneas incluye el asistente de Terminal.
5. Cada sesión recibe la misma tarea, el mismo adjunto y el nombre del intérprete. Solo varían las instrucciones del especialista si eliges agentes distintos. Las sesiones empiezan sin historial y no reciben los borradores de las otras. Se ejecutan en paralelo salvo la cola de archivos GGUF. Los proveedores pueden aplicar sus propias colas. Cada sesión dispone de treinta minutos y muestra el tiempo transcurrido. Puedes detener una o todas.
6. Si una sesión falla o la detienes, **Continuar** envía al mismo modelo la tarea y el texto recibido para que lo complete. **Reintentar** empieza de nuevo y **Cambiar modelo** permite elegir otro agente, proveedor o modelo, con la opción de continuar lo recibido. Con **Añadir otro modelo** sumas otra versión en cualquier momento, hasta ocho, con cuatro llamadas simultáneas como máximo.
7. Compara los resultados, la duración, los tokens y el coste comunicado. **Vista previa** muestra las páginas web y los SVG en tamaño de escritorio o de móvil. Amplía una versión para verla a tamaño completo y cambiar entre ellas en el mismo sitio. En **Proyecto**, selecciona una ruta para ver el mismo archivo en todas las versiones. Se resaltan las líneas distintas respecto a la primera versión que lo incluye. Los archivos grandes se muestran sin resaltar. La estrella señala tu favorita en esta comparación. Los pulgares registran la utilidad de cada respuesta en Analíticas.

Cada resultado se guarda solo al terminar, también si queda a medias, en `Documentos\Nexo\Comparaciones`. La carpeta de cada comparación contiene la tarea, el adjunto, un informe por sesión y una subcarpeta con los archivos de cada versión. Al sustituir un intento, su informe se conserva como `A-anterior.md`. En **Comparaciones guardadas**, debajo del formulario, puedes abrirlas otra vez, añadir otro modelo o borrarlas. **Editar tarea** recupera en el formulario la tarea, el adjunto, el formato y hasta cuatro sesiones. Al comparar de nuevo se crea otra comparación y la guardada no cambia. Revisa el código antes de ejecutarlo.

La vista previa ejecuta el código del modelo en un marco aislado, sin acceso a Nexo, a sus órdenes ni a tus archivos. Puede cargar recursos externos por HTTPS. Los vídeos incrustados, las ventanas emergentes y los mensajes de `alert` están bloqueados, y lo que la página guarda se pierde al recargarla. **Abrir en el navegador** abre la copia guardada sin esas restricciones. Los proyectos que necesitan compilarse solo muestran su código.

Los modelos entregan texto. Cada versión admite hasta 64 archivos y 512 KiB en total. Nexo no lee automáticamente tu proyecto y valida las rutas antes de escribir. Comparar no genera todavía imágenes de mapa de bits ni vídeo.

![Selección de Antigravity, OpenCode y un modelo GGUF en Comparar](capturas/proveedores.png)

![Dos variantes de un proyecto de prueba con diferencias en el mismo archivo](capturas/comparar.png)

*La captura utiliza modelos de prueba locales.*

### Conversación y privacidad

- El asistente trabaja con texto. No controla la sesión interactiva ni recibe automáticamente el directorio, los archivos o la salida de la consola. **Insertar** deja una sola línea pendiente en la sesión activa. Comprueba el contenido antes de pulsar Intro.
- Puedes adjuntar una selección, el último bloque, la pantalla visible o texto pegado. El editor permite eliminar datos sensibles. Límites en UTF-8 de 16 KiB por tarea y 32 KiB por adjunto.
- Se incluyen hasta seis intercambios recientes completos, con un máximo de 32 KiB. Al cambiar de proveedor con historial se pide confirmación. **Nueva conversación** descarta los turnos, vuelve al modo automático y conserva las preferencias generales.
- Los procesos de Codex y Claude reciben la consulta por la entrada estándar en una carpeta temporal. Se solicitan modos sin persistencia y con herramientas restringidas. Las CLI se ejecutan con la cuenta del usuario. Estas medidas no constituyen una máquina virtual. Los proveedores pueden añadir sus instrucciones de sistema y las directivas de administración de la organización.
- Para evitar incorporar el contexto de otros proyectos, Nexo pide a Codex que excluya el catálogo de habilidades y las instrucciones del proyecto. Si hay `AGENTS.md` o `AGENTS.override.md` global, crea un perfil temporal dentro de `CODEX_HOME`. Si la sesión de la CLI está en un archivo, la referencia mediante un enlace simbólico local que se elimina con el perfil. Nexo no lee ni copia las credenciales. Si Windows no permite crear el enlace se cancela el envío. El modo de autenticación basado exclusivamente en el almacén de credenciales del sistema no se ha verificado con este perfil.
- A Claude Code se le pide el modo restringido, sin herramientas ni servidores MCP externos, con las [instrucciones de proyecto](https://code.claude.com/docs/en/memory) en `managed-only` y la [memoria automática desactivada](https://code.claude.com/docs/en/env-vars). Los ajustes se aplican solo al proceso de esa llamada.
- Antigravity, OpenCode, Kimi Code y DeepSeek Harness reciben el texto por la entrada estándar en una carpeta temporal. Se solicitan [restricciones de herramientas en Antigravity](https://antigravity.google/docs/permissions/), reglas de denegación en OpenCode, un agente sin herramientas en Kimi y un perfil de solo lectura con herramientas desactivadas en DeepSeek Harness. Warp lee el encargo de una habilidad temporal y usa los permisos del perfil indicado por el usuario. Las CLI pueden aplicar sus propias extensiones, instrucciones y políticas de historial.
- Nexo mantiene en memoria la conversación y hasta 80 bloques de PowerShell por panel. Si la salida es extensa, guarda un extracto final señalado como parcial. El intérprete, el sistema operativo y los servicios externos pueden conservar sus propios historiales.
- Las preferencias y las carpetas recientes se almacenan en el perfil local de WebView2. La base SQLite de Nexo se guarda en `%LOCALAPPDATA%\com.agenciarse.nexo\usage.sqlite3`. Contiene identificadores, fechas, agente, proveedor, modelo, estado, duración, consumo y votos. Las preguntas, las respuestas y la salida de la consola no forman parte del esquema.
- La lista de pestañas abiertas está en `sessions.json`, en la misma carpeta. Contiene el intérprete, la carpeta y el identificador de cada conversación, sin órdenes, títulos ni mensajes.
- Los arranques, los cierres y los fallos internos se anotan en `nexo.log`, en la misma carpeta, con la hora UTC y la versión. No incluye órdenes, salida de la consola, títulos ni carpetas. Al llegar a 256 KiB pasa a `nexo.old.log`, que sustituye al anterior.
- El botón **Borrar métricas** elimina también las valoraciones y reinicia el historial de selección. Nexo guarda la fecha del borrado para excluir los turnos anteriores, sin modificar los archivos de las CLI. Los CSV exportados en Descargas se gestionan por separado.

### Analíticas

**Todo el equipo** combina las métricas de Nexo con la actividad que guardan otras aplicaciones en tu perfil de Windows. Incluye tareas en curso. En **Proveedores** puedes ver qué proveedores tuvieron actividad y cuáles carecen de registros en el periodo elegido. Instalar un modelo o consultar su catálogo no suma llamadas.

| Proveedor | Historial que se puede recuperar fuera de Nexo |
|---|---|
| Codex y Claude Code | Sesiones interactivas de `CODEX_HOME` y `CLAUDE_CONFIG_DIR`. Por defecto, `~/.codex` y `~/.claude` |
| Antigravity (agy) | Conversaciones de `~/.gemini/antigravity-cli`. Los pasos del modelo se agrupan por turno del usuario |
| OpenCode | Bases SQLite de las dos generaciones del cliente en `~/.local/share/opencode` |
| Kimi Code | Diarios de la sesión principal en `~/.kimi-code` y `~/.kimi` |
| DeepSeek Harness | Sesiones en `~/.dsh`, incluidos los diarios comprimidos con Zstandard |
| Warp | Consultas del agente en la base local de Warp. El historial puede carecer de tiempos y tokens por turno |
| Ollama | Conversaciones de la aplicación de escritorio en `%LOCALAPPDATA%\Ollama\db.sqlite` |
| Locales | Respuestas de LM Studio en `~/.lmstudio/conversations` y generaciones de DevIA en `~/Documents/DevIA/Sitios`. Los pasos de generación se distinguen de los tokens |

**Solo Nexo** limita el informe y el CSV al asistente, Comparar y los turnos que Nexo ha podido vincular a una pestaña. Para el asistente y Comparar cuentan los nueve proveedores, incluidos los GGUF y los servidores locales. Un archivo o bloqueo de sesión permite asociar algunas conversaciones de Codex, Claude Code, agy, Kimi y DeepSeek Harness con su proceso. Cuando varias aplicaciones comparten una base sin identificar la pestaña, la actividad externa solo aparece en **Todo el equipo**.

La lectura inicial puede tardar varios segundos. Mientras la página esté abierta, el historial se actualiza cada pocos segundos. La reconstrucción usa los registros locales en modo de lectura, mantiene las métricas en memoria y evita contar dos veces el mismo turno. Se excluyen los subagentes y las llamadas automáticas reconocibles. Las consultas externas sin un registro compatible, como las enviadas directamente a una API local sin historial, quedan fuera del informe.

Puedes consultar los últimos 7, 30 o 90 días del calendario local. La gráfica alterna llamadas, tokens, tiempo medio y coste comunicado. Las flechas izquierda y derecha cambian de fecha. La clasificación se ordena al pulsar la cabecera de una columna, donde una flecha marca el orden activo, o con **Ordenar por**. Se puede ordenar por llamadas, tokens, menor tiempo medio, errores, coste comunicado o proporción de respuestas útiles. Las cifras ausentes se colocan al final. Las barras expresan el peso en el total de la métrica elegida, salvo en las valoraciones, que representan la proporción de votos positivos, y los tiempos, que se comparan con el mayor tiempo medio. El detalle incluye tiempos, errores, cancelaciones, tokens de entrada, salida y caché, coste y valoraciones. El CSV agrupa por proveedor y modelo, con separador de punto y coma.

Cada sesión de Comparar cuenta como una tarea distinta, también al reintentar. Una tarea con Segunda opinión puede agrupar dos llamadas. La media y el percentil 95 usan solo llamadas completadas con duración conocida. Los datos ausentes se indican con una raya o una celda vacía. Nexo suma el coste que informa el cliente, que puede diferir de la factura o de una suscripción. El total de tokens requiere cifras de entrada y salida e incluye la caché una sola vez.

![Analíticas de Nexo con datos sintéticos](capturas/analiticas.png)

*La captura utiliza una base aislada con datos sintéticos para ilustrar el panel.*

## Terminal y atajos

Cada pestaña muestra el nombre de la sesión activa. Pasa el puntero para leerlo completo si supera los 26 caracteres. En Claude Code, Codex, Antigravity (`agy`), Kimi Code y DeepSeek Harness, Nexo comprueba qué proceso tiene abierta la sesión antes de leer su título. Dos sesiones en la misma carpeta pueden tener nombres distintos y los cambios de nombre aparecen aunque no envíes otro mensaje.

Cualquier programa puede dar un título a su pestaña con las secuencias de terminal OSC 0 o 2. Cuando falta un nombre de sesión, Nexo usa ese título o, en su defecto, el nombre del programa con la carpeta o el número de pestaña. Al salir del programa vuelve a aparecer el intérprete. La identificación del programa por sí sola no atribuye actividad en Analíticas.

La terminal utiliza Cascadia Mono cuando está instalada y lleva JetBrains Mono como alternativa. Al cambiar el tamaño de letra ajusta la separación de las columnas para que el ancho de dos celdas se aproxime a la altura de una fila. Así se conservan las proporciones de los dibujos de bloques y puntos.

### Reabrir las sesiones

Al abrir Nexo vuelven las pestañas de la última vez, con su orden, la división en paneles, el intérprete y la carpeta. En Claude Code, Codex y Antigravity también se retoma la conversación con la orden de cada cliente (`claude --resume`, `codex resume` y `agy --conversation`). Retomarla no envía ningún mensaje. La pestaña que tenías a la vista arranca primero y los demás agentes lo hacen de uno en uno. Si escribes en una pestaña antes de que arranque su agente, Nexo deja el intérprete libre.

- La lista se guarda mientras trabajas, unos segundos después de cada cambio, y al cerrar. Así se recupera también tras un cierre inesperado.
- La salida anterior de la consola, los bloques y los procesos en marcha no se recuperan. Los demás programas y agentes vuelven como un intérprete en su carpeta.
- Las opciones con las que abriste el agente en la línea de órdenes no se repiten.
- Si la carpeta ya no existe, se abre el intérprete en tu carpeta personal. En CMD, Git Bash y WSL se usa la carpeta inicial de la sesión.
- Una segunda ventana de Nexo abierta a la vez empieza con una pestaña nueva y no modifica la lista.

Puedes desactivarlo en **Ajustes → Reabrir al iniciar**. Al hacerlo se vacía la lista guardada.

### Comunicación entre agentes

Puente es un buzón local. Los agentes que trabajan en la misma carpeta, o en el mismo repositorio, pueden verse, enviarse mensajes y reservar archivos para no pisarse. Funciona con Claude Code, Codex, Antigravity, OpenCode y Kimi Code. Para usarlo, pídeselo con tus palabras: «mira en Puente quién más está trabajando aquí y avísale cuando termines».

- **Activarlo.** Nexo lo ofrece una vez, con los agentes detectados ya marcados. Después está en **Ajustes → Comunicación entre agentes**, con un interruptor general y uno por agente. Los cambios se aplican a las sesiones que abras desde entonces.
- **Qué cambia.** Nexo añade a la configuración de cada agente un servidor MCP y los avisos de sesión. Por eso funciona también fuera de Nexo. Antes guarda una copia en `%LOCALAPPDATA%\Puente\nexo\copias`. Al desactivarlo quita solo lo que añadió.
- **Codex** pide revisar los avisos una vez, con `/hooks`. Hasta entonces puede usar el buzón, pero no recibe recordatorios.
- **Cuándo llega un mensaje.** Claude Code se reactiva con un mensaje directo aunque esté en espera, y ese turno consume cuota. Los demás lo ven en su siguiente turno o al consultar el buzón.
- **Si ya tienes Puente instalado** por tu cuenta, Nexo lo indica en Ajustes y no lo modifica. Las dos ediciones comparten el mismo buzón.
- **Sin cambios.** Si un archivo tiene comentarios o un formato que Nexo no puede conservar, no lo toca y explica el motivo.
- **Antes de borrar Nexo**, desactiva Puente en Ajustes. Si no, los agentes seguirán conectados.

Los mensajes son información de otro agente, no órdenes tuyas, y así se les indica. Cada agente conserva sus permisos. El asistente y Comparar no participan.

### Encargos de otras aplicaciones

Otra aplicación de tu usuario puede dejar un encargo para Claude Code, Codex o Antigravity. Nexo lo abre en una pestaña nueva de PowerShell, en la carpeta indicada, e inicia el agente con el texto y con los permisos en modo manual (en Codex y Antigravity, además, con su sandbox).

En **Ajustes → Encargos de otras aplicaciones** puedes elegir **Automático** para Claude Code. Revisa entonces cada acción y solo pregunta o bloquea en las que ve con riesgo. Solo tú puedes cambiarlo: el encargo no puede pedir un modo de permisos. Tenlo en cuenta si los encargos llevan texto de otras personas, como un correo.

- El encargo es un archivo JSON en `%LOCALAPPDATA%\com.agenciarse.nexo\encargos` con tres datos: agente, carpeta y texto. No admite órdenes. Nexo descarta los agentes desconocidos, las carpetas de red o inexistentes, los textos de más de 16.000 caracteres y los archivos con más de dos minutos.
- El texto se borra del disco al iniciar el agente. Queda en el historial del propio agente.
- Con 16 terminales abiertas el encargo espera hasta que haya sitio o caduque.

### Actualizaciones automáticas

Desde la 0.19.0, Nexo busca versiones nuevas en las [releases de GitHub](https://github.com/agenciaRSE/nexo-terminal/releases) a los 15 segundos de abrirse y después cada 6 horas. Si hay una, la descarga, comprueba su firma y su hash, la arranca un instante para confirmar que Windows la permite y sustituye `Nexo.exe` en su carpeta. La ventana abierta sigue con la versión anterior y las sesiones no se tocan.

- **Ajustes → Actualizar automáticamente** lo desactiva. **Buscar ahora** lo hace en el momento y explica el motivo si falla.
- Si la firma no es válida, la descarga llega dañada, Windows bloquea el archivo o no se puede escribir en la carpeta, se conserva la versión que tienes. El motivo queda en `nexo.log`.
- GitHub recibe la dirección IP del equipo, como en cualquier descarga. No se envía ningún otro dato.
- La versión anterior queda como `Nexo.exe.<número>.old` hasta el siguiente arranque.

Las versiones 0.18.2 y anteriores no se actualizan solas. Descarga una vez la nueva desde GitHub.

### Versión nueva pendiente

Cuando hay una versión más nueva en la ruta desde la que abriste Nexo, la barra inferior muestra **«0.19.0 lista · Reiniciar»** con el número que corresponda. Al pulsarlo se pide confirmación, se guardan las pestañas, se cierra la ventana y se abre la versión nueva. Nexo nunca se reinicia solo.

### Marcas y avisos de los agentes

| Estado | Pestaña |
|---|---|
| Ha terminado | Marca verde hasta que abres la pestaña. Roja si el turno falla |
| Espera respuesta | Fondo y borde ámbar, con un punto que pulsa, hasta que respondes |

Si la sesión no está a la vista, aparece además una tarjeta que la abre con un clic. Si estás en otra aplicación, Nexo parpadea en la barra de tareas y envía una notificación de Windows. Al pulsarla se abre su pestaña. Los turnos que DeskWidgets ya muestra no se repiten como notificación de Windows. Puedes desactivar las tarjetas y las notificaciones en **Ajustes → Avisos de agentes**. Las marcas se mantienen.

El estado de espera se lee del archivo de sesión de Claude Code y del título de la terminal en Codex. Antigravity, Kimi Code y DeepSeek Harness solo indican el final de cada turno. OpenCode y Warp avisan cuando envían una campana o una notificación de terminal. Los turnos que interrumpes no generan avisos. Para que Windows muestre el nombre y el icono, Nexo se registra en `HKCU\Software\Classes\AppUserModelId\com.agenciarse.nexo`.

### Pestañas en la barra lateral

**Ctrl + Mayús + B**, el botón junto a **+** o **Ajustes → Pestañas** cambian las pestañas entre la parte superior y una barra lateral, que muestra también el estado de cada sesión. En ventanas estrechas la barra se reduce a los números. La rueda del ratón desplaza las pestañas que no caben en cualquiera de las dos posiciones.

Con [**DeskWidgets 1.9**](https://github.com/agenciaRSE/deskwidgets) en ejecución, abre **Hoy** una vez y activa los avisos de sesiones en Preferencias. Cada turno registrado en una pestaña genera un aviso con el agente y el título o identificador de sesión. El asistente identifica la consulta y Comparar conserva la letra A–D incluso al reintentar. Nexo envía solo etiquetas de sesión y estado mediante un mensaje local de Windows. Los avisos esperan al desbloqueo del escritorio y están sujetos a la configuración de notificaciones del sistema.

PowerShell y PowerShell 7 admiten bloques de comandos. Se inician sin perfil, con un prompt ligero que indica carpeta, resultado y duración. CMD y Git Bash funcionan como consolas interactivas. WSL requiere una distribución lista para usarse. Nexo permite hasta 16 sesiones simultáneas y dos paneles por pestaña.

### Carpeta de las pestañas nuevas

**+**, **Ctrl + Mayús + T** y **Ctrl + Mayús + D** abren la sesión en la carpeta de la que tienes seleccionada, también si hay un agente en marcha. **Elegir intérprete y carpeta** la propone y puedes cambiarla. La pestaña nueva usa el intérprete predeterminado y el panel, el de su pestaña.

- En PowerShell cuenta la carpeta actual. En CMD, Git Bash y WSL, la carpeta con la que se abrió la sesión.
- La **Carpeta inicial** de Ajustes se usa cuando no hay ninguna sesión abierta, si la carpeta ya no existe o si la sesión está en una ruta de red o en otro proveedor de PowerShell, como el registro.

### Abrir un agente con el botón derecho

Haz **clic derecho** en la terminal, elige con las flechas o el ratón y pulsa **Intro**. El menú muestra los agentes de línea de comandos que Nexo encuentra en el `PATH`, como Claude Code, Codex, Antigravity, Kimi Code u OpenCode. El último que usaste aparece seleccionado.

- Si PowerShell está libre y sin texto escrito, el agente se abre en la misma pestaña. Si no, y siempre en CMD, Git Bash y WSL, se abre una pestaña nueva en la misma carpeta. El título del menú lo indica.
- **Ctrl + Intro** o **Ctrl + clic** abren siempre una pestaña nueva. Una letra salta al agente que empieza por ella y **Esc** cierra el menú.
- También permite **Copiar** la selección y **Pegar**. El clic derecho ya no selecciona la palabra ni llega a los programas que usan el ratón.
- Desde WSL, el agente se abre en PowerShell.

Sin ratón, usa **Abrir un agente** en la paleta de acciones.

### Nuevo proyecto

**Nuevo proyecto** está en la lista de la carpeta de la barra inferior y en la paleta de acciones. Escribe el nombre, elige la ubicación y pulsa **Intro**: Nexo crea la carpeta y la abre en una pestaña nueva. Propone la última ubicación usada y las de tus carpetas recientes. Nunca sustituye una carpeta que ya existe.

### Tamaño de la ventana

Nexo vuelve a abrirse con el tamaño y la posición que tenía, también maximizado. Si la pantalla ya no está conectada, aparece en otra. Los datos se guardan en `window.json`. Una segunda ventana usa el tamaño inicial.

### Carpetas recientes

**Ctrl + Mayús + O**, la **carpeta de la barra inferior** o la paleta de acciones abren la lista de las últimas 30 carpetas, desde cualquier vista. Escribe para filtrar y usa las flechas.

- **Intro** cambia la carpeta de la pestaña si PowerShell está libre. Si no, abre una pestaña nueva.
- **Ctrl + Intro** o **+** abren siempre una pestaña nueva. **×** quita la carpeta de la lista.
- Una carpeta entra en la lista cuando la sesión permanece en ella dos segundos. Tu carpeta personal no se incluye. En CMD, Git Bash y WSL solo cuenta la carpeta inicial.
- Si la carpeta ya no existe o está en un disco desconectado, Nexo lo indica y la conserva hasta que la quites.

**Elegir otra carpeta…** muestra las carpetas dentro de Nexo. Escribe para filtrar, **Intro** entra en la carpeta, **Retroceso** sube un nivel y **Nueva carpeta** crea una. También puedes escribir o pegar la ruta. No usa el selector de Windows, que se bloquea si no responde un programa que añade opciones al Explorador, como los de sincronización. Si una ubicación no contesta, Nexo lo indica y puedes cancelar o elegir otra. Si PowerShell está libre y sin texto escrito, **Cambiar carpeta** la aplica en la misma pestaña con `Set-Location`. Con un agente o una orden en marcha, un texto a medias, CMD, Git Bash o WSL, **Abrir en Terminal** crea una pestaña con el mismo intérprete y conserva la sesión anterior. El botón y el diálogo indican cuál de las dos cosas va a pasar. Para abrir siempre otra pestaña usa **Elegir intérprete y carpeta**, junto a **+**. La carpeta inicial de Ajustes no cambia. Si cancelas, sigues en la vista actual. En PowerShell la barra sigue los cambios de carpeta. En los demás intérpretes muestra la carpeta inicial.

[Ver una orden de PowerShell con su duración, resultado y salida](capturas/bloques.png)

| Atajo | Acción |
|---|---|
| Ctrl + K o Ctrl + Mayús + P | Paleta de acciones |
| Ctrl + Mayús + T | Abrir pestaña |
| Ctrl + Mayús + O | Carpetas recientes |
| Ctrl + Tab o Ctrl + Mayús + Tab | Cambiar de pestaña |
| Arrastrar la pestaña o Ctrl + Mayús + Re Pág / Av Pág | Cambiar el orden de las pestañas. Esc cancela el arrastre |
| Rueda del ratón sobre las pestañas | Desplazar las que no caben |
| Ctrl + Mayús + B | Pestañas arriba o en la barra lateral |
| Ctrl + Mayús + D | Dividir el panel |
| Ctrl + W | Cerrar la pestaña actual. Para borrar una palabra usa Ctrl + Retroceso |
| Ctrl + Mayús + W | Cerrar el panel activo |
| Ctrl + Mayús + H | Bloques de comandos |
| Ctrl + Mayús + F | Buscar en la sesión |
| Clic derecho | Elegir un agente instalado, copiar o pegar |
| Ctrl + clic izquierdo o botón central (rueda) | Abrir un enlace HTTP o HTTPS de la terminal en el navegador predeterminado |
| Ctrl + C | Copiar la selección o enviar la interrupción si no hay selección |
| Ctrl + V | Pegar texto o, en los agentes compatibles, una imagen |
| Ctrl + ← o → | Mover el cursor por palabras |
| Ctrl + Mayús + ← o → | Ampliar o reducir la selección por palabras |
| Ctrl + Retroceso o Ctrl + Supr | Borrar la palabra anterior o la siguiente |
| Flechas, Intro y Esc | Cambiar la opción, confirmar o cancelar en la revisión de pegado |
| Ctrl + Mayús + C o V | Copiar o pegar con el atajo alternativo |
| Ctrl + Insert o Mayús + Insert | Copiar la selección o pegar con revisión de varias líneas |
| Ctrl + Mayús + L | Limpiar consola y bloques |
| Ctrl + Mayús + A | Mostrar u ocultar el asistente |
| Ctrl + coma | Ajustes |
| Ctrl + signo más, menos o cero | Ampliar, reducir o restaurar el tamaño de letra |
| ↑ / ↓ | Recuperar mensajes anteriores o volver al borrador en el Asistente y en Comparar |
| Mayús + Intro | Nueva línea en PowerShell, Git Bash, los agentes compatibles, el asistente y Comparar |
| Alt + Intro | Mantener el atajo del programa en la terminal |
| Ctrl + Intro o Ctrl + Mayús + Intro en PowerShell | Insertar una línea encima o debajo del cursor |
| Mayús + Re Pág o Av Pág | Desplazar el historial de la terminal o enviar el atajo al programa a pantalla completa |
| Ctrl + Intro | Revisar los envíos desde la tarea común de Comparar |

En un cuadro vacío, pulsa **↑** para recuperar el último mensaje. Cada pulsación retrocede un mensaje. **↓** avanza hasta tu borrador y recupera la posición del cursor. Puedes editar lo recuperado antes de enviarlo. Si estás escribiendo varias líneas, las flechas mueven el cursor hasta llegar a la primera o última línea. En la terminal, PowerShell, Codex y las demás aplicaciones reciben las flechas directamente.

El Asistente y Comparar conservan cada uno hasta 100 textos enviados en memoria, también si falla la respuesta. Las repeticiones consecutivas se agrupan. Las flechas no recuperan adjuntos ni envían nada al modelo. **Nueva conversación** y **Nueva comparación** borran el historial de su propio cuadro al confirmar. Cerrar la ventana borra ambos.

En la terminal, **Intro** conserva su función normal. Para los agentes que admiten **Alt + Intro** como salto de línea, Nexo también reconoce **Mayús + Intro**. En Git Bash y WSL, la inserción de un salto literal requiere un prompt reconocible de Readline. En CMD y en otros programas la acción depende del editor en uso.

Pasa el ratón por un enlace para comprobar el dominio de destino. **Ctrl + clic** o el **botón central** (pulsar la rueda) abren la dirección completa, incluso cuando el programa muestra una etiqueta abreviada (OSC 8). También funciona con URL escritas como texto. Puedes seleccionar el enlace con el ratón sin abrirlo.

En **PowerShell**, al escribir `"` o `'` Nexo añade la comilla de cierre después del cursor. Si escribes la de cierre, el cursor pasa por encima, y Retroceso dentro de unas comillas vacías borra las dos. Con texto seleccionado, lo pone entre comillas. No actúa junto a una palabra, dentro de otras comillas, en las líneas de continuación (`>>`) ni al pegar. Puedes desactivarlo en **Ajustes → Cerrar las comillas**. CMD, Git Bash, WSL y los agentes conservan su comportamiento.

La terminal copia el texto al soltar el ratón. Puedes desactivar **Copiar al seleccionar** en Ajustes. Para copiar una selección hecha con el teclado, pulsa **Ctrl + C**. Los cuadros de Nexo y PowerShell conservan la edición de Windows. En los campos de entrada de Claude Code, Codex, CMD y los prompts habituales de Git Bash y WSL, Nexo permite seleccionar y sustituir palabras en la línea visible. Otros programas controlan sus propios atajos.

Con una imagen en el portapapeles, **Ctrl + V** envía al agente su propio atajo para adjuntarla. Funciona en Claude Code, Codex, Antigravity, OpenCode y Kimi Code cuando Nexo ha reconocido el programa. **Alt + V** sigue llegando directamente al agente. Si el portapapeles contiene texto e imagen, se pega el texto.

Al pegar varias líneas o caracteres de control se abre una revisión con **Pegar texto** seleccionado. Comprueba el contenido antes de pulsar **Intro**. Según el programa activo, los saltos de línea pueden ejecutar comandos. Una flecha cambia a **Cancelar** y **Esc** vuelve a la terminal sin pegar.
