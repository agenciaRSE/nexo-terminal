# Pruebas de Nexo

## Alcance del 20 de diciembre de 2026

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

La prueba estrecha emula el tamaño de un iPhone 14 en el WebView de Windows. El producto está diseñado para funcionar en Windows. Las cuatro vistas conservaron el mismo ancho del área principal y la misma posición de la navegación. No hubo desbordamiento horizontal. La comprobación automática de accesibilidad en escritorio terminó sin infracciones detectadas en las cuatro vistas. Sigue siendo necesario validar la experiencia con lectores de pantalla reales.

Se verificaron los ejecutables y las opciones locales de Codex y Claude Code. Las respuestas usadas para las pruebas fueron sintéticas. La prueba de Ollama usó el protocolo HTTP de un servidor controlado en el equipo. Estas pruebas no miden la calidad de las respuestas de los modelos ni verifican la cuota o los permisos de una cuenta.

## Pruebas automatizadas

Usa una consola de desarrollo con los requisitos del [README](../README.md). Desde la raíz del proyecto, ejecuta cada paso y comprueba su código de salida.

```powershell
npm.cmd ci
npm.cmd run build
npm.cmd run format:check
npm.cmd test
cargo test --locked --all-targets --features desktop -- --test-threads=2
cargo clippy --locked --all-targets --features desktop -- -D warnings
```

Las pruebas de Rust sin ventana se pueden ejecutar con `cargo test --locked --lib --tests`. El directorio `examples` contiene los ensayos de [rendimiento](RENDIMIENTO.md).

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
4. Escribe `NEXO_QA Dame un comando para ver la fecha` en el asistente. Activa **Segunda opinión** y confirma los dos destinos. Con la prioridad equilibrada se esperan los modelos de prueba de 1 y 32 mil millones de parámetros. La respuesta debe incluir `Get-Date`. Al usar **Insertar**, la línea queda pendiente en PowerShell.
5. Comprueba en Analíticas una tarea, dos llamadas y 262 tokens sintéticos. Vota una respuesta y comprueba el cambio. Usa `NEXO_QA SLOW` para cancelar a mitad de respuesta y `NEXO_QA FAIL` para comprobar la recuperación tras un error.
6. Si necesitas más datos, ejecuta `node qa/series.mjs mock101` con el mismo identificador desde una tercera consola. Solo acepta bases creadas previamente bajo `%LOCALAPPDATA%\NexoBuild\qa\mockN\data`. Cambia de periodo para actualizar la vista. Los CSV se escriben en Descargas incluso en depuración.
7. Cierra la ventana de prueba, detén el servidor con Ctrl + C y cierra las consolas temporales. No copies el directorio de prueba al perfil de uso normal.

Las órdenes del intérprete se ejecutan en el equipo del usuario incluso en esta prueba. El servidor de prueba simula únicamente las respuestas del proveedor.
