# Rendimiento de Nexo

Mediciones locales del 20 de diciembre de 2026 en Windows 11 ARM64, compilación `release` con Rust 1.100.1, MSVC 14.44 y 32 GB de RAM. Son pruebas de desarrollo en un equipo compartido con carga variable. Las comparaciones iniciales corresponden a la versión 0.2.0 y sus iteraciones previas. La sección de la 0.2.1 recoge las mediciones de la versión distribuida. No se midió otro producto.

## Respuesta a la escritura

`examples/latency.rs` inicia una sesión de CMD mediante ConPTY, define una variable y envía una orden que expande esa variable. El cronómetro empieza al encolar la entrada en Rust y termina cuando el lector recibe la cadena ya expandida. Se descartan cinco órdenes de calentamiento y se conservan 80 por tanda. En modo interactivo hay una pausa de 20 ms entre órdenes. En modo continuo, cada orden sale en cuanto se recibe la anterior.

| Tanda | Interactivo p50 | Interactivo p95 | Continuo p50 | Continuo p95 |
|---|---:|---:|---:|---:|
| Agrupación sin prioridad, 1 | 10,47 ms | 17,03 ms | 15,29 ms | 16,60 ms |
| Agrupación sin prioridad, 2 | 10,57 ms | 275,64 ms | 15,45 ms | 16,23 ms |
| Entrada prioritaria, 1 | 0,74 ms | 2,73 ms | 0,42 ms | 1,39 ms |
| Entrada prioritaria, 2 | 0,98 ms | 4,24 ms | 0,42 ms | 1,06 ms |

La segunda tanda inicial tuvo pausas anómalas, con p99 de 1920,07 ms. Se conserva para mostrar la variación. En las dos tandas finales el p99 interactivo fue de 11,30 y 11,15 ms. Los resultados incluyen el intérprete y el transporte de la consola. Quedan fuera el envío a la interfaz, el dibujado, el teclado físico y la inferencia.

Nexo da prioridad a los primeros 512 bytes después de escribir, para que el eco pueda salir directamente. Cuando el volumen crece, el productor avisa al alcanzar 16 KiB o al detectar una ráfaga de 2 ms. La resolución de los temporizadores y la planificación de Windows pueden prolongar esas esperas.

## Salida continua

`examples/throughput.rs` crea un archivo temporal con 40.000 líneas, lo lee con `type` en una consola de 120 × 30 y cuenta los mensajes hasta el marcador final. Cada tanda transporta unos 2,6 MB. El receptor de Rust confirma la recepción inmediatamente, sin WebView.

| Medida | Lecturas individuales | Agrupación y entrada prioritaria |
|---|---:|---:|
| Mensajes por pasada | 32.823 / 32.828 / 32.706 / 33.206 / 32.860 | 612 / 629 / 643 / 648 / 621 |
| Mediana de mensajes | 32.828 | 629 |
| Mediana de tiempo | 1281,6 ms | 1339,0 ms |
| Intervalo de tiempo | 1262,4–9380,7 ms | 1299,3–1370,7 ms |

La reducción de mensajes fue del 98,1 %. Se eligió esta configuración por el menor número de entregas a la interfaz y la respuesta a la escritura. La mediana de tiempo del lector aumentó un 4,5 % en esta prueba.

En la aplicación, la cola de agregación admite hasta 64 KiB y el envío limita a 256 KiB los bytes pendientes de confirmación por sesión. La interfaz confirma el consumo desde el callback de escritura de xterm.js. Estas cotas no incluyen el historial, los buffers del sistema ni las copias temporales. Véanse la [guía de flujo de xterm.js](https://xtermjs.org/docs/guides/flowcontrol/) y la [documentación de ConPTY](https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session).

La prueba de integración verifica las 12.000 filas de una ráfaga. En la ventana de Tauri también se comprobó que la búsqueda encontraba la última línea de una salida de 12.000 filas y que el bloque marcaba la salida parcial al rebasar el historial.

## Selección de agente y modelo

`examples/router_bench.rs` mide `route` en Rust con nueve modelos sintéticos en memoria y sin historial. La consulta breve busca el diagnóstico de un error de PowerShell. La larga repite 24 veces una descripción de migración y solicita una revisión adicional.

| Prueba | Iteraciones por tanda | Mediana inicial | Mediana optimizada |
|---|---:|---:|---:|
| Consulta breve | 20.000 | 1,48 µs | 0,48 µs |
| Texto largo con revisión | 5.000 | 26,36 µs | 9,27 µs |

Se hicieron cinco tandas de cada prueba. Las medianas de selección excluyen SQLite, comunicación entre procesos y llamadas a los proveedores. La vista previa espera 125 ms después de la última edición para evitar peticiones en cada tecla.

En la 0.2.1 la clasificación se prueba con 65 ejemplos fijos en español e inglés. Hay pruebas independientes para las repreguntas cortas y los cambios de intención. Verifican regresiones concretas. No permiten estimar la precisión general del selector ni la calidad de las respuestas de los modelos.

## Memoria y reposo

Una muestra de la edición ARM64 0.2.0 extraída del ZIP, con una pestaña de PowerShell y WebGL, dio 6,4 MiB de memoria privada en Nexo, 200,1 MiB sumados en seis procesos de WebView2, 53,5 MiB en PowerShell y 1,8 MiB en el proceso de consola. En siete segundos sin actividad, el incremento de tiempo de CPU fue de 0 s en Nexo, 0,031 s en WebView2 y 0,016 s en PowerShell. Estas muestras dependen de la versión del sistema, el perfil del navegador y la configuración del intérprete.

En una sesión independiente de depuración con el navegador de pruebas conectado se abrieron cuatro pestañas de CMD además de PowerShell. Al cerrarlas, terminaron los cuatro procesos de CMD y Nexo pasó de 7,8 a 6,6 MiB de memoria privada. Las capturas y las herramientas de desarrollo afectan al consumo del navegador. La medición de depuración no permite estimar el coste total por pestaña de la versión distribuida.

## Comprobación de la 0.2.1

Se repitieron los ensayos con el ejecutable de cada ejemplo en ARM64 nativo. El proceso de CMD arrancó en 98,5 ms.

| Modo | Órdenes | p50 | p95 | p99 |
|---|---:|---:|---:|---:|
| Interactivo | 80 | 0,84 ms | 3,77 ms | 23,50 ms |
| Continuo | 80 | 0,42 ms | 0,68 ms | 1,84 ms |

Las cinco pasadas de 40.000 líneas generaron 773, 660, 613, 647 y 630 mensajes. Tardaron 1687,2, 1420,1, 1301,1, 1364,9 y 6383,6 ms respectivamente. Frente a la medición inicial de lecturas individuales, las medianas de 647 mensajes y 1420,1 ms representan un 98,0 % menos de entregas y un 10,8 % más de tiempo del lector. La carga del equipo varió entre pasadas. La reducción de mensajes no implica una aceleración equivalente de la consola.

| Selección en memoria | Iteraciones por tanda | Tiempo por decisión en las cinco tandas, ordenado | Mediana |
|---|---:|---|---:|
| Consulta breve | 20.000 | 0,34 / 0,35 / 0,42 / 0,48 / 0,57 µs | 0,42 µs |
| Texto largo con revisión | 5.000 | 8,13 / 8,42 / 9,12 / 9,16 / 10,14 µs | 9,12 µs |

Estos tiempos miden exclusivamente la elección de agente y modelo en Rust. Las solicitudes a los modelos dependen de la conexión, el proveedor y el tamaño de la conversación.

Con la edición ARM64 0.2.1 extraída del ZIP, una pestaña de PowerShell y WebGL activo se midieron 260,4 MiB de memoria privada en total. En una segunda lectura tras siete segundos sin interacción, el proceso de Nexo y el de PowerShell no acumularon tiempo de CPU medible y los de WebView2 sumaron 0,078 s. Son datos puntuales en un perfil de WebView2 nuevo.

| Proceso | Instancias | Memoria privada |
|---|---:|---:|
| Nexo | 1 | 6,5 MiB |
| WebView2 | 6 | 198,5 MiB |
| PowerShell | 1 | 53,6 MiB |
| Consola de Windows | 1 | 1,8 MiB |

## Repetir las mediciones

Desde una consola con Rust y las herramientas de compilación de Windows, en la raíz del proyecto, ejecutar por separado cada prueba y conservar las pasadas completas.

```powershell
cargo run --release --locked --example latency
cargo run --release --locked --example throughput
cargo run --release --locked --example router_bench
```

Conviene registrar arquitectura, carga del equipo, versión del compilador, shell y dimensiones. La rama principal contiene la implementación final. Los datos de las iteraciones intermedias se incluyen arriba como referencia.

## Seguimiento de agentes sin preguntar cada segundo · 29 de diciembre de 2026

Para saber qué conversación hay en cada panel, Nexo pregunta a Windows qué procesos tienen abierto cada bloqueo o diario. Esa consulta (`FileProcessIdsUsingFileInformation`) costaba unos 65 ms por archivo en este equipo y se repetía en cada pasada. Con 9 paneles y varios Codex abiertos, un hilo de la versión 0.26.1 ocupaba entre el 77 y el 90 % de un núcleo.

Ahora `src/live/owners.rs` recuerda la respuesta. Vuelve a preguntar si cambia el bloqueo, si alguien escribe en un archivo sin dueño conocido o si se abre o se cierra un agente. Además repasa una respuesta de más de 60 segundos por pasada, como máximo.

| 9 paneles, 7 conversaciones, 51 archivos | Tiempo por pasada |
|---|---:|
| Preguntando siempre | 3.620 ms |
| Recordando la respuesta, mediana de 15 pasadas | 37 ms |
| Recordando la respuesta, máximo | 42 ms |

Las dos formas encontraron las mismas conversaciones. Se repite con `NEXO_TEST_ROOTS` y `cargo test --features desktop --lib local_polls -- --ignored --nocapture`. Es una compilación de depuración y las 15 pasadas no incluyen repasos por antigüedad. No se ha medido todavía en la aplicación distribuida.
