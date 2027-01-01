# Pruebas de Nexo

## Botón central en los enlaces en la versión 0.26.3 · 1 de enero de 2027

1. Pasa el ratón por un enlace y pulsa la rueda, sin Ctrl. Se abre una vez en el navegador, también con texto seleccionado en otra parte. Sirve para los ratones cuyo programa puede enviar el botón central, pero no Ctrl + clic.
2. Ctrl + clic sigue igual. El clic normal, el derecho, el arrastre y el botón central fuera de un enlace no abren nada.

## Consumo con varios agentes abiertos en la versión 0.26.2 · 29 de diciembre de 2026

1. Con varios Codex abiertos, el proceso de Nexo no debe ocupar un núcleo. En la 0.26.1 llegaba al 90 %.
2. Al abrir, retomar o cerrar una sesión de Codex, el nombre y el estado de la pestaña cambian en unos segundos.

`src/live/owners.rs` tiene pruebas de los bloqueos, los diarios y los repasos. Con 9 paneles reales en ARM64 se encontraron las mismas conversaciones que preguntando siempre. No se probó con una sesión real de Antigravity.

## Muse Glimmer 1.5 y carpeta IA en la versión 0.26.1 · 26 de diciembre de 2026

1. Con `dflash-Muse-Glimmer-1.5-30B-….gguf` en la carpeta del modelo, el catálogo muestra solo Muse y el servidor temporal recibe `-md` y `--spec-type draft-dflash2`. Si no arranca así, se vuelve a cargar sin el acelerador.
2. Los modelos de `~/IA/Modelos` aparecen en Locales. Sin `llama-server.exe` en el `PATH`, se usa el de `~/IA/llama.cpp` antes que el de DevIA.

Inferencia real en ARM64 con Muse Glimmer 1.5, NemoChonk Nano y Qwen4 mediante `catalog --check-gguf`. Muse no atiende a `enable_thinking` y con su esfuerzo predeterminado gastó 3.652 tokens en una suma. Con `--reasoning-effort low` fueron 191. La carga sin acelerador tras un fallo no se probó con un motor antiguo.

## Interfaz en inglés en la versión 0.26.0 · 26 de diciembre de 2026

1. Con Windows en español la interfaz sale en español. En inglés o en cualquier otro idioma, en inglés.
2. **Ajustes → Idioma** fija uno de los dos. Se aplica al volver a abrir Nexo y se conserva.
3. Con la interfaz en inglés, los errores del motor, el motivo de la asignación y el CSV también salen en inglés.

Un texto de la interfaz sin traducir no compila. `qa/i18n.test.mjs` comprueba además que cada mensaje del motor tenga su texto en inglés. Las pantallas se revisaron en Chromium con un motor simulado, a 1320, 768 y 390 px y sin desbordamiento horizontal. El cambio de idioma y un error real del motor se probaron en WebView2 sobre un escritorio aparte, en ARM64, con Windows en español. No se probó en un Windows en inglés.

## Foco al seleccionar la ventana en la versión 0.25.2 · 24 de diciembre de 2026

1. Deja el foco en un botón o en ninguna parte, pasa a otra aplicación y vuelve. El teclado queda en el panel activo de la terminal, también con la pestaña dividida.
2. Haz clic en la barra inferior, la de título, **Maximizar** y la zona vacía de la barra lateral. Después de cada uno se puede escribir.
3. Con la búsqueda, un diálogo o el campo del Asistente en uso, volver a la ventana no les quita el foco. Tab sigue recorriendo los botones.

Se probó en WebView2 sobre un escritorio aparte, en ARM64. Ese escritorio no tiene ventana en primer plano: para simular el cambio hay que unir las colas de entrada con `AttachThreadInput` y mover el foco. No se probó con Alt + Tab real.

## Selector propio, nuevo proyecto y tamaño de la ventana en la versión 0.25.1 · 24 de diciembre de 2026

1. En **Elegir otra carpeta…**, entra, sube, filtra y crea una carpeta. Repite dentro de una carpeta sincronizada con su programa colgado: el selector de Windows se bloqueaba ahí y este no. Con una ubicación que no contesta aparece el error a los seis segundos y **Cancelar** funciona. Haz los clics con el ratón, no por código, para detectar botones tapados.
2. En **Nuevo proyecto**, `a?b` y un nombre que ya existe se rechazan sin cerrar el formulario. `Diseño d'or & [2]` se crea y se abre en otra pestaña.
3. Mueve la ventana y cambia su tamaño, termina el proceso sin cerrarlo y ábrelo: vuelve al mismo sitio. Repite maximizada y con un `window.json` dañado o de una pantalla que ya no está.

Se probó en WebView2 sobre un escritorio aparte, en ARM64, a 1320, 390 y 320 px, con una sola pantalla. WebView2 no arranca en un escritorio oculto creado desde una terminal de administrador: hay que lanzar la prueba con los permisos normales del usuario.

## Permisos de los encargos en la versión 0.24.0 · 24 de diciembre de 2026

1. Con un perfil nuevo, **Ajustes → Encargos de otras aplicaciones** muestra **Manual** y un encargo inicia `claude --permission-mode manual`, aunque su JSON pida otro modo.
2. Al elegir **Automático**, el siguiente encargo usa `auto`. La elección se conserva al recargar.

Se probó en WebView2 sobre un escritorio aparte, en ARM64, a 1320, 390 y 320 px, interceptando la orden antes de abrir Claude Code.

## Agentes con el botón derecho en la versión 0.23.0 · 24 de diciembre de 2026

1. Con PowerShell libre, haz clic derecho, baja con la flecha y pulsa Intro. El agente arranca en la misma pestaña. Al repetir, aparece seleccionado.
2. Con texto a medias, una orden en marcha o CMD, el título dice **en una pestaña nueva** y el agente se abre en otra con la misma carpeta, también si se llama `Proyecto d'or & [2]`.
3. Con texto seleccionado aparece **Copiar** y la selección se conserva. Esc y un clic fuera cierran el menú y devuelven el teclado a la terminal.
4. Un programa que activa el seguimiento del ratón no recibe el clic derecho.

Se probó en WebView2 sobre un escritorio aparte, en ARM64, a 1320, 390 y 320 px, con simuladores y con Claude Code real hasta su primera pantalla. No se probaron WSL ni Git Bash.

## Comunicación entre agentes en la versión 0.22.0 · 23 de diciembre de 2026

En una compilación de depuración, `NEXO_QA_HOME` lleva también a esa carpeta la configuración de los agentes, y `NEXO_QA_AGENTS=claude,codex` indica cuáles se dan por instalados.

1. Con un perfil nuevo aparece la tarjeta con los agentes marcados. Antes de pulsar **Activar** no debe haber cambiado ningún archivo. Desmarca uno y comprueba que sigue igual.
2. En Ajustes, cambia un agente y después el interruptor general. Al desactivar todo, los archivos vuelven a ser idénticos a los de partida. Al reiniciar no vuelve a preguntar.
3. Con otra instalación de Puente, no aparece la tarjeta y Ajustes muestra **Activo**, sin interruptor.

`puente/tests/interop.py` enfrenta el programa incluido con la edición de Python: protocolo, avisos de los cinco clientes, reservas y reactivación de Claude Code. Las pruebas de `src/bridge` cubren rutas con espacios, archivos con comentarios, cambios posteriores de Codex, la vuelta atrás si algo falla y la actualización con sesiones abiertas.

Se probaron Claude Code, Codex, OpenCode 1 y 2 y Kimi Code reales, en perfiles temporales y con un proveedor simulado: reciben las ocho herramientas y Claude Code y Codex completan un mensaje, su confirmación y la respuesta. Con Antigravity se comprobaron los archivos y los avisos, no una conversación real.

## Carpeta de las pestañas nuevas en la versión 0.21.0 · 23 de diciembre de 2026

1. Cambia de carpeta en una pestaña y pulsa **+**. La nueva empieza en ella, también con nombres como `Proyecto d'or & [2]`. `Get-Location` debe devolver la misma ruta.
2. Con tres pestañas en carpetas distintas, vuelve a la segunda y pulsa **Ctrl + Mayús + T**. Cuenta la seleccionada, no la última abierta.
3. Con `ping` en marcha, **Ctrl + Mayús + D** divide en la misma carpeta. **Elegir intérprete y carpeta** la propone y CMD se abre en ella.
4. Desde `HKLM:\SOFTWARE`, o si la carpeta se ha borrado, se usa la **Carpeta inicial** de Ajustes.

Se probó en WebView2 sobre un escritorio aparte, en ARM64. La carpeta que comunica un agente se comprobó solo con la prueba automática.

## Carpetas recientes en la versión 0.20.0 · 23 de diciembre de 2026

1. Pasa por varias carpetas, con nombres como `beta [2] & 'x'` y `gamma ñ`, y quédate más de dos segundos en cada una. **Ctrl + Mayús + O** las muestra de la última a la primera, sin la actual ni las que solo cruzaste.
2. Filtra y pulsa Intro: cambia la misma pestaña. Con **Ctrl + Intro** se abre otra. Con `ping` en marcha siempre se abre otra y no aparece **+**.
3. Borra una carpeta de la lista en el disco y elígela: el diálogo avisa y sigue abierto. **×** la quita.
4. Desde Analíticas, Esc mantiene la vista. Al reiniciar Nexo, las pestañas recuperadas no cambian el orden.

Se probó en WebView2 sobre un escritorio aparte, en ARM64, a 1320, 768, 390 y 320 px y sin desbordamiento horizontal. No se probaron carpetas de red.

## Cierre de comillas en la versión 0.20.0 · 23 de diciembre de 2026

En PowerShell, escribe `echo "a b"` y `echo 'x'` tecla a tecla: la orden queda igual, sin comillas de más. Tras una sola comilla aparece la pareja y Retroceso borra las dos. `don't`, unas comillas dentro de otras y un texto pegado, también de varias líneas, no se completan. Repite con el ajuste desactivado y con `Read-Host` en marcha.

## Actualizaciones automáticas en la versión 0.19.0 · 23 de diciembre de 2026

Una compilación de depuración no busca versiones, salvo que reciba `NEXO_QA_UPDATE_URL` (servidor local con las rutas de las releases) y `NEXO_QA_UPDATE_KEY` (clave pública en hexadecimal). Compílala con un número anterior y sirve el paquete firmado de la versión actual.

1. Sin release o sin conexión, la búsqueda automática no muestra nada. **Buscar ahora** explica el fallo.
2. Con el manifiesto cambiado o un byte distinto en el ZIP, se rechaza y `Nexo.exe` conserva su versión.
3. Con el paquete correcto, `Nexo.exe` pasa a la versión nueva con la ventana abierta y la barra inferior ofrece reiniciar. Otra búsqueda no repite la descarga.

Las pruebas de `src/updater.rs` cubren la firma con el vector de la RFC 6979, el cambio de un ejecutable en marcha, la limpieza posterior y la recuperación si falla.

## Cambiar la carpeta en la misma pestaña en la versión 0.18.2 · 23 de diciembre de 2026

1. Con PowerShell libre, pulsa la carpeta de la barra inferior. El diálogo se titula **Cambiar la carpeta de esta pestaña** y al confirmar no aparece otra pestaña. Repite con nombres que lleven `[2]`, `&`, `'`, `’`, `$(calc)` y una ruta más larga que la ventana. `Get-Location` debe devolver la ruta literal.
2. Escribe `dir foo` sin enviarlo. El botón ofrece una pestaña nueva y vuelve a ofrecer la misma al borrar el texto. Tampoco cambia la pestaña con una orden del historial recuperada, con `ping` en marcha ni con `cmd` abierto dentro de PowerShell.
3. Cierra la sesión con `exit` y pulsa **Reabrir**. Empieza en la última carpeta.

Windows PowerShell sustituye en pantalla los caracteres que faltan en su página de códigos, como `’`. `emptyPrompt` admite cualquier carácter en esas posiciones.

## Editar una comparación guardada en la versión 0.18.1 · 23 de diciembre de 2026

1. Con un borrador en el formulario, abre una comparación guardada y pulsa **Editar tarea**. Aparecen su tarea, adjunto, formato y sesiones. ↑ recupera el borrador.
2. Cambia el texto, pulsa **Ver resultados** y vuelve a **Editar tarea**. Se conserva lo cambiado.
3. **Añadir otro modelo**, en la cabecera de los resultados, suma una versión también en una comparación guardada.

## Vista previa, guardado y continuación en la versión 0.18.0 · 23 de diciembre de 2026

El simulador `qa/provider.mjs` corta la primera respuesta de `prueba:1b` si la tarea contiene `CUT` y entrega una página hostil si contiene `HOSTIL`.

1. Compara `prueba:1b` y `prueba:8b` con `NEXO_QA CUT`. La primera falla con la página a medias a la vista y las dos quedan en la carpeta de la comparación. **Continuar** la completa sin repetir líneas y conserva `A-anterior.md`.
2. Añade una sesión, marca una favorita y recarga. La comparación aparece en **Comparaciones guardadas**, se abre con sus vistas previas y admite otra sesión en la misma carpeta.
3. Con `NEXO_QA HOSTIL`, la página no puede usar las órdenes de Nexo con la API de Tauri ni con `fetch`, leer otra versión, acceder a la ventana ni abrir la interfaz en un marco. La misma orden desde Nexo sí funciona.

wry añade los scripts de Tauri también a los marcos. El aislamiento depende del origen opaco y de `connect-src` en `src/preview.rs`: no añadas `allow-same-origin` ni `http:`.

Se probó en WebView2 sobre un escritorio aparte, a 1320, 768 y 390 px y sin desbordamiento horizontal. Falta comprobar la continuación con proveedores reales.

## Encargos de otras aplicaciones en la versión 0.17.0 · 22 de diciembre de 2026

1. Con un perfil de prueba, deja en `encargos` un JSON con `agent`, `folder` y `text` para cada agente. Se abre una pestaña por encargo en su carpeta, aunque el nombre lleve corchetes, apóstrofo, ñ o `&`. Repite cortando por CDP la respuesta de `take_orders`: no se abre ninguna pestaña dos veces.
2. Un agente desconocido o una carpeta inexistente no abren nada. Un campo `command` se ignora.
3. En PowerShell 5.1, un simulador recibe el texto en un solo argumento, idéntico, con comillas, barras finales, saltos de línea, `$( )`, `%PATH%` y emojis. El archivo de texto se borra.

ConPTY toma el `Path` del registro, así que los simuladores antepuestos en el entorno no se usan y arrancan los agentes reales. Para el punto 3, copia el archivo que prepara Nexo y ejecuta aparte la orden de `orderCommand`.

## Respuestas perdidas en la versión 0.16.0 · 22 de diciembre de 2026

Cuando falla una petición, Tauri la envía otra vez aunque el motor ya la hubiera atendido. Los bloques de 1 KiB o más se anuncian con su posición y la interfaz los pide con `terminal_read`. El motor los conserva hasta que se confirman como pintados. Las escrituras van numeradas, las confirmaciones llevan el total acumulado y abrir dos veces el mismo identificador no crea otra sesión.

1. Con tres pestañas, corta por CDP (`Fetch.failRequest`, fase Response) la respuesta de `terminal_read` e imprime 600 KB. Repite con `terminal_write`, `terminal_ack` y `open_terminal`, cada vez en un arranque nuevo.
2. Una orden enviada durante el corte se ejecuta una sola vez. La pestaña termina de imprimir, admite más órdenes y las demás siguen abiertas.
3. `nexo.log` anota un `fallo-canal` y ningún `bloque perdido`. Este último solo aparece si fallan cuatro lecturas seguidas. En ese caso la terminal muestra «falta parte de la salida» y continúa.

Con 10 MB por pasada en compilación de depuración, seis pasadas tardaron entre 6,6 y 11,4 s en 0.15.0 y entre 6,9 y 9,3 s en 0.16.0, en un equipo con otras tareas en marcha.

## Versión pendiente y registro de fallos en la versión 0.15.0 · 22 de diciembre de 2026

1. Abre una copia de depuración compilada como 0.14.0 con este mismo código. Mueve su ejecutable y deja en su lugar uno de la 0.15.0. En un minuto aparece el aviso en la barra inferior. Cancelar no cierra nada. Reiniciar cierra la antigua y abre la nueva con las mismas pestañas.
2. Con tres pestañas, corta por CDP (`Fetch.failRequest`, fase Request) una petición a `ipc.localhost` e imprime 600 KB en cada una. Las tres terminan, ninguna se cierra y `nexo.log` anota `fallo-canal` con el comando, la duración y las peticiones en curso.
3. Comprueba que `nexo.log` contiene `inicio` y `cierre` y ningún texto de la terminal.

Windows responde con la versión cargada en memoria si se consulta la ruta de un módulo abierto. Por eso `src/update.rs` lee el archivo por su ruta literal.

Si se cortaba la respuesta de `plugin:__TAURI_CHANNEL__|fetch` (fase Response), la pestaña dejaba de mostrar salida. Corregido en 0.16.0.

La prueba se hizo en WebView2 sobre un escritorio de Windows aparte. El aviso cabe en la barra a 1320, 768, 390 y 320 px, sin desbordamiento horizontal.

## Reabrir sesiones en la versión 0.14.0 · 22 de diciembre de 2026

1. Con el perfil de prueba y las copias de `terminal_agent` en el `Path`, abre `claude` y `codex` en dos carpetas, una con corchetes en el nombre. Divide la segunda pestaña y añade una tercera sin agente. Cierra Nexo y ábrelo de nuevo. Deben volver las tres pestañas, con la misma a la vista, la división, las carpetas y los identificadores que muestra `READY`.
2. Abre a la vez una segunda ventana con el mismo `NEXO_QA_HOME` y otra carpeta de WebView2. Empieza con una pestaña y `sessions.json` no cambia.
3. Escribe `quit` en un agente y espera cinco segundos. Su conversación desaparece de `sessions.json`.
4. Termina el proceso de Nexo sin cerrarlo y ábrelo. Repite recargando la página. Las pestañas vuelven en ambos casos.
5. Desactiva **Reabrir al iniciar**. La lista queda vacía y el siguiente arranque abre una pestaña.

Al apagar Windows los agentes terminan antes que Nexo. Por eso la lista espera tres segundos sin cambios antes de guardarse. El apagado real no se ha probado.

En Analíticas, pulsa la cabecera **Tokens**. La tabla, la flecha y **Ordenar por** deben coincidir.

## Ctrl + W en la versión 0.13.1 · 22 de diciembre de 2026

Con el foco en la terminal, Ctrl + W pide confirmación y cierra la pestaña completa, también si está dividida. Cancelar conserva la sesión. En un cuadro de texto no cierra nada. Ctrl + Mayús + W sigue cerrando solo el panel activo.

## Marcas, avisos y barra lateral en la versión 0.13.0 · 22 de diciembre de 2026

1. Con el perfil de prueba, ejecuta las copias de `terminal_agent` como `claude.exe` y `codex.exe` en dos pestañas. `ask` simula una pregunta, `answer` la contesta, `finish` termina el turno, `next` empieza otro y `menu` abre un menú propio, que no debe marcarse.
2. Cambia de pestaña antes de cada orden. La espera se marca en ámbar y el final en verde. La tarjeta abre su sesión. En la sesión a la vista no aparece ninguna tarjeta. Al abrir la pestaña se borra la marca verde y se mantiene la ámbar.
3. Con otra aplicación delante, el aviso también sale para la pestaña activa. En depuración con `NEXO_QA_HOME`, las notificaciones de Windows se escriben en `alerts.jsonl` y no se muestran.
4. Pulsa Ctrl + Mayús + B. Arrastra una pestaña en vertical, divide el panel y recarga la interfaz. La posición se conserva y al volver arriba la terminal recupera su tamaño.
5. Abre más pestañas de las que caben y usa la rueda en ambos sentidos.

La secuencia se probó en WebView2 a 1320, 1024, 768, 390 y 320 px, sin desbordamiento horizontal. También con Claude Code 2.1.355 y Codex 0.179 reales, con una pregunta y un permiso. Las preguntas de confianza en la carpeta que muestran al arrancar no publican estado y quedan sin marcar. La prueba opcional `cargo test --locked --features desktop --lib alerts:: -- --ignored` entrega a Windows una notificación oculta y la retira. El clic en una notificación real y el parpadeo de la barra de tareas quedan pendientes de comprobar a mano.

## Imágenes con Ctrl + V en la versión 0.12.0 · 22 de diciembre de 2026

1. Copia una imagen sin texto y pulsa Ctrl + V en PowerShell. Debe aparecer un aviso y no escribirse nada.
2. Repite en Claude Code, Codex, Antigravity y las dos generaciones de OpenCode. La imagen debe quedar adjunta en el borrador. OpenCode 1 puede tardar unos segundos. Alt + V sigue llegando directamente al agente.
3. Copia varias líneas de texto. Ctrl + V debe abrir la revisión de siempre. Si el portapapeles contiene texto e imagen, se pega el texto.

Los cinco clientes se probaron con una imagen real en WebView2. Kimi Code aparece como `node` hasta que guarda una sesión, por lo que Nexo envía Alt + V a los programas de Node. Se comprobó que un proceso de Node recibe esa tecla. Queda pendiente adjuntar una imagen real en Kimi Code. DeepSeek Harness muestra un aviso porque no se encontró un atajo de imagen en su cliente de terminal.

Un fallo puntual del canal interno de Tauri cerraba todas las sesiones a la vez hasta 0.11.0. Tauri pasa entonces a `postMessage` y entrega los bloques de 1 KiB o más como listas de números, que Nexo tomaba por el final de la sesión. La prueba rechaza una petición `fetch`, imprime 3.000 líneas en varias pestañas y comprueba que siguen abiertas y completas.

Si la interfaz se recarga, las sesiones anteriores se cierran y las nuevas funcionan. Hasta 0.11.0 cada pestaña nueva mostraba «La sesión ya existe» y había que reiniciar Nexo.

Las pruebas con ventana se ejecutan en un escritorio de Windows aparte y con eventos de pegado sintéticos para no tapar el trabajo en curso ni modificar el portapapeles.

## Orden de las pestañas en la versión 0.11.0 · 22 de diciembre de 2026

1. Abre cuatro pestañas. Arrastra la primera dos puestos a la derecha y la última más allá del principio. Las vecinas se apartan durante el arrastre. Al soltar, la pestaña movida queda activa, con su misma sesión y el teclado en la terminal.
2. Pulsa Esc durante un arrastre. Se conservan el orden y la pestaña activa, y el teclado vuelve a la terminal. Un movimiento de menos de 5 px cuenta como clic. Si se abre o se cierra una sesión durante el arrastre, este se cancela.
3. Con Ctrl + Mayús + Re Pág y Av Pág mueve la pestaña activa. Al llegar a un extremo se detiene.
4. Con más pestañas de las que caben, lleva una hasta el borde. La barra se desplaza sola.

Se probó con entrada de ratón y teclado en WebView2 sobre un perfil aislado, en escritorio y a 390 × 844, sin desbordamiento horizontal. En pantalla táctil el gesto sigue desplazando la barra y no reordena. La misma prueba pasó en los ejecutables empaquetados de ARM64 y de x64 bajo emulación. Pasaron 45 pruebas de interfaz y 80 de Rust en ARM64, el tipado, el formato y Clippy.

## Enlaces de terminal en la versión 0.10.0 · 22 de diciembre de 2026

1. En PowerShell muestra un enlace OSC 8 con una etiqueta abreviada y una URL HTTP de prueba con parámetros repetidos y caracteres codificados. Al pasar el ratón, comprueba que la ayuda solo muestra el origen y el atajo. Con Ctrl + clic izquierdo el navegador debe recibir una sola petición al destino completo.
2. Repite con una URL escrita como texto y pulsa en la segunda fila después de que la terminal la divida. Prueba también el clic normal, otros botones y el arrastre dentro del enlace. Ninguno de estos últimos gestos debe abrir el navegador.
3. Prueba una ruta local, un enlace de archivo y una URL con usuario y contraseña. Comprueba que se bloquean y que los mensajes de error omiten la dirección.

Se reprodujo el aviso anterior en 0.9.0. En 0.10.0 se verificaron las peticiones en un servidor local con WebGL y DOM. Se revisó la terminal a 390 × 844 y en escritorio. Las cinco vistas mantuvieron la posición y anchura de la navegación y el contenido entre 320 y 1440 px. Pasaron 44 pruebas de interfaz y 80 de Rust por arquitectura, el tipado, el formato y Clippy. Se comprobaron los dos ZIP, sus SHA-256 y el arranque en Windows ARM64 y x64 bajo emulación.

## Terminal, teclado y títulos en la versión 0.9.0 · 21 de diciembre de 2026

1. Abre Codex y Claude Code en pestañas distintas. Revisa los dibujos al arrancar con WebGL y con DOM. Cambia el tamaño de letra entre 11 y 24 px y vuelve a 14. A 1410 × 930, sin bienvenida ni asistente, la celda de WebGL pasó de 8 × 23 a 8 × 16 px y la terminal de 33 a 48 filas. La celda de DOM midió 8,2 × 16 px. A 14 px se comprobó la proporción de WebGL con escalas del 100 %, 125 %, 150 %, 175 % y 200 %.
2. En un borrador de Codex y otro de Claude Code, escribe tres líneas usando primero Mayús + Intro y después Alt + Intro. Comprueba que ambas quedan en el mismo borrador. Selecciona la última palabra con Ctrl + Mayús + ←, cópiala con Ctrl + Insert y sustitúyela por un salto de línea. Con Mayús + Insert y Ctrl + V, verifica que el pegado de varias líneas se puede revisar y cancelar. Se usaron perfiles aislados y datos de prueba para el portapapeles.
3. En PowerShell alterna Mayús + Intro, Retroceso y Esc. La siguiente letra debe aparecer sin Alt. Ctrl + Intro y Ctrl + Mayús + Intro insertan una línea arriba y abajo respectivamente. En Git Bash escribe tres líneas seguidas con Mayús + Intro y cancela con Ctrl + C. WSL se cubrió con pruebas unitarias del prompt. En Asistente y Comparar, Mayús + Intro añade una línea y Alt + Intro deja el texto sin enviar.
4. Abre dos sesiones de Antigravity en la misma carpeta. Renombra una sin enviar otro turno. Solo su pestaña debe cambiar y las métricas deben mantenerse. Al terminar el proceso debe reaparecer el intérprete. La prueba automática usa marcadores abiertos por otro proceso y una base temporal en modo WAL. La prueba opcional `local_agy_titles` acepta en `NEXO_TEST_AGY_ROOTS` los PID de los intérpretes separados por comas. Verifica los vínculos en modo de solo lectura y solo imprime el número de paneles comprobados. Se validaron dos sesiones reales.
5. Con un perfil temporal se probaron dos procesos de Antigravity, Kimi Code, DeepSeek Harness y un programa sin integración. Se comprobaron la actualización de los nombres, la prioridad de los títulos OSC sobre el nombre del ejecutable y la salida de los cinco programas. También se probaron títulos ausentes o ambiguos, procesos anidados y sesiones de otros paneles.

Pasaron 41 pruebas de interfaz y 78 pruebas de Rust en cada arquitectura, además del tipado, el formato y Clippy. Se revisaron las cinco vistas por tramos a 390 × 844 y en escritorio. El contenido y la navegación conservaron su posición y anchura sin desbordamiento horizontal a 320, 390, 768, 1024, 1320 y 1440 px.

Se verificaron los dos ZIP, sus SHA-256, la arquitectura del ejecutable y la ausencia de opciones de depuración. Se abrieron las copias extraídas en Windows ARM64, una de forma nativa y la x64 bajo emulación. Se comprobaron el selector de carpeta, Comparar, Ajustes y los nueve proveedores de Analíticas.

## Carpetas y teclado en la versión 0.8.0 · 21 de diciembre de 2026

1. Pulsa la carpeta de la barra inferior con una sesión abierta. Cancela y comprueba que conservas la vista, el intérprete y el texto en curso. Repite desde Ajustes, elige una carpeta llamada `Diseño de pruebas & García [2]` y confirma **Abrir en Terminal**. La pestaña nueva debe empezar en esa ruta con el mismo intérprete. Repite con PowerShell, CMD y Git Bash. Al cerrar todas las pestañas, **Abrir carpeta** inicia una con el intérprete predeterminado.
2. Escribe `uno dos tres`. Prueba Ctrl + ← y →. Desde el final, Ctrl + Mayús + ← selecciona «tres», otra pulsación amplía a «dos tres» y Ctrl + Mayús + → vuelve a «tres». Copia con Ctrl + C y sustituye la palabra escribiendo. Prueba Ctrl + Retroceso y Ctrl + Supr. Con el cursor en un proceso de prueba y sin selección, Ctrl + C debe seguir interrumpiéndolo.
3. En Claude Code y Codex pulsa Ctrl + V con dos líneas de prueba. Comprueba el foco inicial en **Pegar texto**, las cuatro flechas, Intro y Esc. Cancelar debe mantener el texto y su selección. Aceptar debe sustituir la selección y permitir editar la segunda línea. Al cerrar una sesión el foco inicial sigue en **Cancelar**.

Se probaron los clientes interactivos en WebView2 con perfiles aislados. El envío de prueba de Claude Code al servidor local y los hooks de [Puente](https://github.com/agenciaRSE/agent-bridge) en Claude Code y Codex funcionaron desde Nexo sin elevación. Para WSL se probó el formato de la línea de entrada en `qa/terminal-words.test.mjs`. Este equipo no tenía ninguna distribución instalada.

Pasaron 31 pruebas de interfaz y 73 de Rust por arquitectura, además del tipado, el formato y Clippy. Se revisaron las cinco vistas por tramos a 390 × 844 y de nuevo en escritorio. La navegación y el contenido mantuvieron su posición y anchura sin desbordamiento horizontal a 320, 390, 768, 1024, 1320 y 1440 píxeles.

Se verificaron los ZIP y sus SHA-256. En los portátiles ARM64 y x64 se comprobó el arranque, el acceso al selector de carpeta, Comparar, Ajustes y los nueve proveedores de Analíticas.

## Historial con flechas en la versión 0.7.0 · 21 de diciembre de 2026

Ejecuta `node --test qa/prompt-history.test.mjs` para repetir las siete pruebas del historial. Para probarlo en WebView2, usa el perfil aislado con `qa/provider.mjs` descrito más abajo.

1. En el Asistente, envía `NEXO_QA primer mensaje`, otro texto que empiece por `NEXO_QA ` y ocupe dos líneas, y por último `NEXO_QA FAIL`. El servidor devuelve un error 503 en el tercer envío.
2. Escribe un borrador y deja el cursor en medio. Pulsa ↑ tres veces. Deben aparecer el envío fallido, el texto de dos líneas y el primer mensaje. Mantén ↑ al llegar al más antiguo y vuelve con ↓. Comprueba que se recuperan el borrador y el cursor. Las flechas no envían consultas ni recuperan adjuntos de mensajes anteriores.
3. En Comparar, confirma dos tareas y vuelve a **Editar tarea**. ↑ debe retroceder desde la tarea visible. Cancela otro envío y comprueba que no se incorpora al historial. Confirmar **Nueva comparación** borra solo las tareas de Comparar. Comprueba el mismo comportamiento en **Nueva conversación** del Asistente.

En una pestaña de Nexo se comprobó el historial nativo de PowerShell y de Codex CLI 0.179.0. Codex recibió una respuesta de un servidor local con los cuatro hooks de Puente activos. En este equipo se probaron también los cuatro eventos por separado en los perfiles `:workspace` e `internet`. Las ocho ejecuciones terminaron con código 0. El acceso al buzón privado se comprobó por MCP.

Pasaron 25 pruebas de interfaz y 70 pruebas de Rust por arquitectura, además del tipado, el formato y Clippy. Se revisaron el Asistente y Comparar por tramos a 390 × 844 y de nuevo en escritorio. Las cinco vistas mantuvieron alineados el contenido y la navegación sin desbordamiento horizontal a 320, 390, 768, 1024, 1320 y 1440 píxeles. Se verificaron los ZIP, sus SHA-256 y el arranque de los portátiles ARM64 y x64.

## Analíticas de los nueve proveedores en la versión 0.6.0 · 21 de diciembre de 2026

Se usaron tres perfiles de depuración independientes. El historial personal se consultó en modo de lectura. Las cifras de ejemplo y la captura del README proceden de datos sintéticos.

| Comprobación | Resultado |
|---|---|
| Registros de agy, OpenCode, Kimi, Warp y LM Studio | Los cinco turnos de prueba suman 257 tokens conocidos. Volver a leerlos mantiene el recuento |
| Diarios de clientes instalados | Dos turnos por cliente de Kimi, OpenCode y DeepSeek Harness con respuestas de un servidor de prueba suman seis turnos y 84 tokens. Se incluyen los registros comprimidos |
| Panel y CSV | Con los nueve proveedores, 11 llamadas y 809 tokens. Se comprobó el detalle de la caché en agy, las celdas vacías de Warp, los periodos de 7, 30 y 90 días y el cambio entre **Todo el equipo** y **Solo Nexo** |
| Historial del equipo | Se contrastaron los turnos de agy, Warp y DevIA con los archivos del perfil. El panel identifica por separado a los proveedores sin registros en el periodo elegido |
| Interfaz en WebView2 | Las cinco vistas conservan la anchura y la posición del contenido y la navegación a 320, 390, 768, 1024, 1320 y 1440 píxeles. Se revisaron Analíticas y Ajustes por tramos a 390 × 844 y se volvió a comprobar el escritorio. A 320 píxeles se verificaron los totales de diez cifras y el nombre completo de agy |
| Portátiles | Se verificaron los SHA-256, la arquitectura y el contenido de cada ZIP. Se abrieron las dos aplicaciones extraídas en perfiles independientes, se comprobaron Comparar y Ajustes y se consultó **Analíticas → Todo el equipo → Proveedores** en ambas |

Pasaron 70 pruebas de Rust en Windows ARM64 y las mismas 70 en x64 bajo emulación, además de 18 pruebas de interfaz, tipado, formato y Clippy. Las pruebas nuevas cubren las dos generaciones de OpenCode y Kimi, archivos en escritura, bases SQLite con WAL, subagentes, mensajes simultáneos, atribución a pestañas, borrado del historial, duración desconocida y distinción entre tokens y pasos de generación.

Para repetir la prueba de los lectores usa `cargo test --locked --features desktop --lib live::`. La prueba opcional `cargo test --locked --features desktop --lib local_history_preview -- --ignored --nocapture` imprime solo agregados. En depuración, `NEXO_QA_HOME` permite aislar tanto la base de Nexo como las carpetas de los clientes. Por ejemplo, el lector de agy busca `gemini/antigravity-cli/conversations` bajo ese directorio. Añadir `NEXO_QA_LOCAL_HISTORY=1` conserva la base de prueba y usa los historiales del usuario. Estos ajustes de prueba quedan excluidos de los binarios de distribución.

## Detección de modelos en la versión 0.5.0 · 21 de diciembre de 2026

En Windows 11 ARM64, el comparador anterior ofrecía cuatro opciones de Codex y tres de Claude Code. En la misma máquina se comprobaron 44 seleccionables en esta versión. El número depende de las instalaciones, las cuentas y los discos conectados. Incluye distintos niveles de esfuerzo de una misma familia.

| Origen | Resultado en el equipo de prueba |
|---|---|
| Codex y Claude Code | Cuatro modelos del catálogo de Codex y tres familias de Claude Code |
| Antigravity | 23 opciones de `agy models`. Arranque en modo de entrada y salida JSON sin enviar consultas a la cuenta |
| OpenCode | Diez opciones de `opencode2`. La versión npm y la segunda versión convivían en el equipo |
| DeepSeek Harness | Modelo `deepseek-official/deepseek-flash` del perfil `headless` |
| Locales | DeepSeek R1 Distill Qwen 32B, Qwen3.8 27B y Qwen4 35B en dos partes. Inferencia real con los tres en llama.cpp |
| Kimi Code y Warp | Detectados, pendientes de configurar. Kimi carecía de proveedor configurado y Warp de un perfil restringido indicado a Nexo |
| Ollama | Sin servicio activo en este equipo. Protocolo verificado con un servidor de pruebas |

Para reproducir la detección en Windows, ejecuta `cargo run --locked --example catalog` desde la raíz. Muestra las claves y los motivos de bloqueo. Para probar un GGUF concreto añade `-- --check-gguf local:gguf/<nombre>` con una clave de la lista. Esta segunda opción carga los pesos y comprueba que llegue una respuesta de texto a una pregunta aritmética. Las métricas se guardan en memoria. Comprueba el resultado de la operación en la salida.

En el comparador se seleccionaron cuatro proveedores, se actualizó el catálogo y se comprobó que la confirmación conservaba las cuatro elecciones. Se canceló antes del envío. También se probaron **Solo Locales**, un proveedor sin configurar y la retirada del servidor elegido. Una selección que desaparece debe bloquear el envío hasta que el usuario elija otra.

Con perfiles de prueba aislados se ejecutó una comparación de cuatro sesiones desde WebView2. OpenCode, Kimi Code y DeepSeek Harness utilizaron sus clientes instalados contra un servidor HTTP de prueba en `127.0.0.1`. La cuarta sesión usó la API local de chat. Se comprobaron los cuatro destinos, la recepción de la tarea sin herramientas, las respuestas, una consulta desde el asistente y los nombres en Analíticas. Las únicas inferencias con pesos reales de esta verificación fueron locales.

Se compararon respuestas de DeepSeek R1 y Qwen3.8 en la aplicación. En otra comparación, Qwen3.8 y Qwen4 entregaron cada uno su versión de `suma.js`. Nexo reconoció el archivo y resaltó las diferencias. Se detuvo la carga de un modelo y se canceló una sesión en cola. La duración del segundo modelo excluyó la espera y se cerró el proceso temporal de llama.cpp. Al retirar un GGUF de prueba y volver a detectar, el asistente y el comparador bloquearon el envío hasta que se eligió un modelo o se volvió explícitamente al modo automático. No se modificaron cuentas ni modelos instalados.

Pasaron 60 pruebas de Rust en ARM64 y las mismas 60 bajo emulación x64, además de 17 pruebas de interfaz, tipado, formato y Clippy. La prueba opcional del historial personal se excluye de la batería habitual. Se revisaron las cinco vistas de WebView2 a 320, 390, 768, 830, 1024 y 1320 píxeles. En cada ancho se mantuvieron la posición y el tamaño de la navegación y el contenido. Se revisaron las capturas por tramos a 390 × 844 y se volvió a comprobar el escritorio.

Se verificaron los hashes, la versión, la arquitectura y el contenido de cada ZIP. Los ejecutables extraídos se abrieron con perfiles separados de WebView2 y mostraron las mismas 44 opciones en el equipo de prueba. Se comprobaron los selectores de Comparar y el estado de cada proveedor en Ajustes mediante la automatización de interfaz de Windows. La edición x64 se ejecutó en Windows ARM64 bajo emulación.

## Actividad de terminal y avisos en la versión 0.4.0 · 21 de diciembre de 2026

- **Historial**. Se contrastaron los intervalos de 7, 30 y 90 días con los archivos del perfil local en una base de pruebas vacía. Cambiar a **Solo Nexo** y volver mantuvo el recuento. La prueba opcional `cargo test --locked --features desktop --lib local_history_preview -- --ignored --nocapture` consulta esos registros en modo de lectura e imprime solo cifras agregadas. La batería habitual usa datos sintéticos.
- **Terminal**. Tras preparar el perfil de prueba descrito más abajo, compila `cargo build --locked --features desktop --example terminal_agent`. Copia el ejemplo en la carpeta temporal `NEXO_QA_HOME` con los nombres `codex.exe` y `claude.exe`. Ejecuta cada copia por su ruta completa en una pestaña distinta. Comprueba los títulos, su texto completo al pasar el puntero, la copia al seleccionar y la revisión del pegado multilínea.
- **En directo**. Abre Analíticas mientras los dos procesos siguen activos. Escribe `more` en cada terminal y luego `finish`. El resultado debe ser dos tareas, dos llamadas correctas y 129 tokens. Repite con las dos opciones de origen. El simulador de Codex también admite `rename` y `next`. Termina cada simulador con `quit`.
- **DeskWidgets**. El perfil de depuración dirige los avisos a un receptor de prueba independiente. Se comprobaron seis avisos con dos terminales, una consulta, una comparación A/B y un reintento de B. El nombre del agente, la sesión y el resultado deben coincidir. La reconstrucción del historial permanece silenciosa.
- **Diseño**. Se midieron el área principal y la navegación en las cinco vistas de WebView2 a 320, 390, 768, 1024 y 1320 píxeles. La revisión de 390 píxeles simula una ventana estrecha en Windows.

## Comparar en la versión 0.3.0 · 20 de diciembre de 2026

En Windows 11 ARM64 pasaron 40 pruebas de Rust, tanto en ARM64 como en x64 bajo emulación, y 12 de la interfaz. Se comprobó el formato, la compilación, el tipado y Clippy. Sigue pendiente la ejecución en un equipo x64 físico.

Una prueba del protocolo espera a que lleguen ambas peticiones antes de responder en orden inverso. Con el mismo agente, las dos entradas son idénticas. Cada destino recibe la tarea y el adjunto sin historial ni borradores ajenos. Se comprueban también los errores de selección antes del envío, el límite compartido de cuatro llamadas, la cancelación, los votos y el guardado completo o sin restos si falla un archivo.

En la ventana de Nexo se probaron grupos de dos y cuatro sesiones, una combinación repetida, respuestas de texto, selección de archivo, líneas distintas, archivos ausentes, favorita, reintento y detención individual y conjunta. Las dos versiones de `index.html` se conservaron en carpetas distintas. Se comprobó el informe, la apertura de una versión en otra pestaña de Terminal y el funcionamiento del asistente y de Segunda opinión. Las respuestas procedían del servidor de prueba local.

Se revisaron las cinco vistas por tramos a 390 × 844 (iPhone 14 emulado en WebView2) y de nuevo a 1320 × 840 con las fuentes cargadas. Se ajustaron la cabecera y el botón **Ver resultados** en ventanas estrechas. En cada tamaño se mantuvieron la posición y el ancho de la navegación y el contenido. No hubo desbordamiento horizontal.

Se comprobaron los SHA-256 de los ZIP y de los archivos extraídos. Se abrieron los ejecutables ARM64 y x64 en perfiles de WebView2 independientes. Ambos detectaron los catálogos de Codex y Claude Code. Se canceló la confirmación antes de consumir cuota. En ARM64 también se comprobó que **Proveedor permitido** filtra los dos selectores y que el envío se desactiva si no hay modelos disponibles.

## Versión 0.2.1 · 20 de diciembre de 2026

Se probó Nexo en Windows 11 sobre un equipo ARM64. Se extrajeron ambos ZIP en carpetas distintas del repositorio y se abrió cada ejecutable. La edición ARM64 se ejecutó de forma nativa y la x64 con la emulación de Windows. Falta la comprobación en un equipo x64 físico.

| Área | Comprobaciones |
|---|---|
| Consola | PowerShell, CMD y Git Bash, cambio de directorio, Unicode, salida de error, división, pestañas, cierre y reapertura |
| Carga | Una ráfaga de 12.000 filas, búsqueda del final, marca de salida parcial y pruebas de latencia de ConPTY |
| Bloques | Comando, duración y resultado en PowerShell. Edición del contexto antes de un diagnóstico |
| Selección | Pruebas en español e inglés, preferencia manual, proveedor fijado, historial, votos, cancelación y cambio de destino |
| Integración | Un proceso local recibió texto por entrada estándar. Un servidor de prueba respondió en fragmentos y recibió la tarea y el borrador en dos pasos distintos |
| Asistente | Revisión opcional, recuperación tras error, cancelación, nueva conversación y orden insertada sin pulsar Intro |
| Analíticas | Actividad de 7, 30 y 90 días, navegación por teclado, desglose, CSV, valores ausentes y borrado en la base de prueba |
| Interfaz | Terminal, Agentes, Analíticas y Ajustes a 390 × 844 y 1320 × 840 con las fuentes cargadas. Se revisó cada vista por tramos, además de la paleta, los adjuntos y el selector |
| Distribución | Arquitectura, versión, licencias y SHA-256 de los cuatro archivos del ZIP durante el empaquetado. Inicio, PowerShell y WebGL tras la extracción |

La prueba estrecha emula el tamaño de un iPhone 14 en el WebView de Windows. El producto está diseñado para funcionar en Windows. Las cuatro vistas conservaron el mismo ancho del área principal y la misma posición de la navegación. No hubo desbordamiento horizontal. Axe 4.12.1 terminó sin infracciones detectadas en las cuatro vistas de escritorio. Señaló para revisión manual el contraste de la bienvenida, la pestaña y las etiquetas del gráfico. Al comparar los colores de texto y fondo en esos puntos se obtuvieron relaciones entre 7,38 y 16,39 a uno. Sigue siendo necesario validar la experiencia con lectores de pantalla reales.

La versión 0.2.1 superó 33 pruebas de Rust y 9 de la interfaz. Uno de los casos de Rust comprueba 65 ejemplos de asignación. Con 221 llamadas sintéticas se verificaron los seis criterios de ordenación de la tabla y los desgloses por agente.

Las pruebas automatizadas usan datos sintéticos. Se verificó el protocolo de Ollama con un servidor local que implementa las rutas de catálogo, capacidades y chat. No se ejecutó una inferencia con pesos reales de Ollama. El servidor de prueba admite fragmentos y errores, lo que permite observar la interfaz con una respuesta interrumpida.

Se realizaron además dos consultas aritméticas reales desde el asistente de escritorio, una con Codex y otra con Claude Code, en conversaciones independientes y sin adjuntos. Ambas dieron el resultado correcto. Las dos se reflejaron en la vista de Analíticas de un perfil de prueba distinto de la instalación normal. Los tiempos y tokens de dos peticiones no permiten comparar la calidad o la velocidad de los proveedores. Las pruebas siguientes no requieren acceso a esas cuentas.

## Pruebas automatizadas

Usa una consola de desarrollo con los requisitos del [README](../README.es.md). Desde la raíz del proyecto, ejecuta cada paso y comprueba su código de salida.

```powershell
npm.cmd ci
npm.cmd run build
npm.cmd run format:check
npm.cmd test
cargo test --locked --all-targets --features desktop -- --test-threads=2
cargo clippy --locked --all-targets --features desktop -- -D warnings
```

Las pruebas de Rust sin ventana se pueden ejecutar con `cargo test --locked --lib --tests`. El directorio `examples` contiene los ensayos de [rendimiento](RENDIMIENTO.md).

## Cerrar lo que abre cada prueba

Una prueba en un escritorio de Windows aparte no deja nada a la vista si se queda abierta. El 22 de diciembre de 2026 aparecieron dos `Nexo-0.11.exe` olvidados desde hacía casi diez horas, con ocho PowerShell y 1,2 GB de memoria entre los dos.

1. Guarda el PID de cada Nexo de prueba al lanzarlo.
2. Ciérralo siempre en un `finally`, también si la prueba falla o se interrumpe, con `taskkill /PID <pid> /T /F`. `/T` incluye las terminales y los procesos de WebView2.
3. Antes de dar la prueba por terminada, comprueba que no queda ninguno:

```powershell
Get-CimInstance Win32_Process -Filter "Name LIKE 'Nexo%'" | Select-Object ProcessId, CreationDate, ExecutablePath
```

No cierres nunca por nombre (`taskkill /IM`, `Stop-Process -Name`): el Nexo de uso normal aloja sesiones de trabajo. Si aparece uno que no has lanzado tú, comprueba su ruta y pregunta antes de cerrarlo.

## Prueba interactiva sin consumir cuota

El modo de prueba solo existe en compilaciones de depuración. Las variables de este ejemplo deben quedar limitadas a una consola temporal. Elige un número de sesión nuevo en cada intento.

1. Abre una consola en el proyecto, ejecuta `node qa/provider.mjs` y anota el puerto temporal. El servicio solo escucha en `127.0.0.1`.
2. En otra consola de desarrollo, prepara una compilación con una carpeta de datos y un perfil de WebView2 independientes.

```powershell
npm.cmd run build
cargo build --locked --features desktop --bin nexo
$qa = Join-Path $env:LOCALAPPDATA 'NexoBuild\qa\mock101'
if (Test-Path -LiteralPath $qa) { throw 'Elige otra sesión vacía' }
$env:NEXO_QA_HOME = Join-Path $qa 'data'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $qa 'webview'
$env:NEXO_QA_PORT = [string][uint16](Read-Host 'Puerto temporal de la primera consola')
.\target\debug\nexo.exe
```

3. Comprueba en Ajustes que solo se ven tres modelos locales con el prefijo `prueba:`. Si aparece algún otro proveedor, cierra la ventana y revisa la compilación y el entorno.
4. Escribe `NEXO_QA Dame un comando para ver la fecha` en el asistente. Activa **Segunda opinión** y confirma los dos destinos. Con la prioridad equilibrada se esperan los identificadores simulados `prueba:1b` y `prueba:32b`. La respuesta debe incluir `Get-Date`. Al usar **Insertar**, la línea queda pendiente en PowerShell.
5. Comprueba en Analíticas una tarea, dos llamadas y 262 tokens sintéticos. Vota una respuesta y comprueba el cambio. Usa `NEXO_QA SLOW` para cancelar a mitad de respuesta y `NEXO_QA FAIL` para comprobar la recuperación tras un error.
6. Si necesitas más datos, ejecuta `node qa/series.mjs mock101` con el mismo identificador desde una tercera consola. Solo acepta bases creadas previamente bajo `%LOCALAPPDATA%\NexoBuild\qa\mockN\data`. Cambia de periodo para actualizar la vista. Los CSV se escriben en Descargas incluso en depuración.
7. Cierra la ventana de prueba, detén el servidor con Ctrl + C y cierra las consolas temporales. No copies el directorio de prueba al perfil de uso normal.

Las órdenes del intérprete se ejecutan en el equipo del usuario incluso en esta prueba. El servidor de prueba simula únicamente las respuestas del proveedor.

### Repetir una comparación de prueba

Con el entorno de depuración de los pasos 1 a 3, abre **Comparar** y sigue esta secuencia antes de cerrar las consolas.

1. Elige **Proyecto** y el agente **Código** con `prueba:8b` y `prueba:1b`. Escribe `NEXO_QA Crea una agenda en HTML y CSS`. Pulsa Ctrl + Intro, comprueba los dos destinos y confirma.
2. Selecciona `index.html` y después `agenda.css`. Deberían resaltarse las diferencias. Solo la versión de `prueba:8b` incluye `LEEME.txt`.
3. Marca una favorita y pulsa **Guardar comparación**. En depuración, busca `Comparacion.txt` y las carpetas A y B bajo `%NEXO_QA_HOME%\projects`. **Guardar proyecto** crea otra carpeta independiente. En la edición distribuida los archivos se guardan en Descargas.
4. En **Editar tarea**, usa `NEXO_QA RETRY`. La primera petición de ese tipo a `prueba:1b` falla una vez por arranque del servidor. Reintenta solo esa sesión y comprueba que la otra conserva su resultado.
5. Con `NEXO_QA SLOW`, detén una sesión y comprueba que la otra sigue recibiendo texto. Cambia a **Respuesta** para comparar texto sin archivos.
