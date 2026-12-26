// English texts for the messages of the Rust engine, which stay in Spanish there and in saved results.
export const engine: Record<string, string> = {
  'No se puede continuar esta respuesta.': 'This response cannot be continued.',
  'Elige entre dos y cuatro sesiones o envía una sola a una comparación abierta.':
    'Choose between two and four sessions, or send a single one to an open comparison.',
  'Elige una combinación de agente y modelo distinta para cada sesión.':
    'Choose a different agent and model combination for each session.',
  'Espera a que terminen las tareas antes de borrar el historial.':
    'Wait for the tasks to finish before clearing the history.',
  'Cambió la selección de modelos. Revisa la nueva propuesta y vuelve a enviar.':
    'The model selection changed. Review the new proposal and send again.',
  'Nexo admite cuatro sesiones de IA simultáneas. Espera a que termine otra tarea o quita una sesión.':
    'Nexo supports four AI sessions at once. Wait for another task to finish or remove a session.',
  'Esta petición ya está en curso.': 'This request is already in progress.',
  'En cola. Esperando a que termine el otro modelo local.':
    'Queued. Waiting for the other local model to finish.',
  'Cargando el modelo local con llama.cpp…': 'Loading the local model with llama.cpp…',
  'El proveedor agotó los {} minutos disponibles para este paso.':
    'The provider used up the {} minutes available for this step.',
  'No se ha podido guardar la medición local de este paso.':
    'The local measurement for this step could not be saved.',
  'Metadatos fuera de rango.': 'Metadata out of range.',
  'Consumo fuera de rango.': 'Usage out of range.',
  'No hay métricas guardadas para esta respuesta.': 'There are no saved metrics for this response.',
  'Periodo no admitido.': 'Unsupported period.',
  '{} es un enlace simbólico. Nexo no lo modifica.': '{} is a symbolic link. Nexo will not modify it.',
  'No se pudo leer {}.': '{} could not be read.',
  'Revisa {}.': 'Check {}.',
  'Otro programa ha cambiado {}. Vuelve a intentarlo.': 'Another program changed {}. Try again.',
  '{} no está en UTF-8.': '{} is not in UTF-8.',
  'No se pudo guardar una copia previa.': 'A backup copy could not be saved.',
  'No se pudo guardar {}.': '{} could not be saved.',
  '{} tiene comentarios o no es un JSON válido. Nexo no lo modifica.':
    '{} has comments or is not valid JSON. Nexo will not modify it.',
  'Ya hay otro «puente» configurado.': 'Another “puente” is already configured.',
  '«{}» no tiene el formato esperado.': '“{}” does not have the expected format.',
  '«hooks» no tiene el formato esperado.': '“hooks” does not have the expected format.',
  'El evento «{}» no tiene el formato esperado.': 'The “{}” event does not have the expected format.',
  'No es un TOML válido. Nexo no lo modifica.': 'This is not valid TOML. Nexo will not modify it.',
  'El formato no permite un cambio seguro. Nexo no lo modifica.':
    'The format does not allow a safe change. Nexo will not modify it.',
  'El programa no ha respondido a tiempo.': 'The program did not respond in time.',
  'OpenCode tiene dos archivos de configuración, opencode.json y opencode.jsonc.':
    'OpenCode has two configuration files, opencode.json and opencode.jsonc.',
  'Lo gestiona otra instalación de Puente. Nexo no la modifica.':
    'Another Puente installation manages it. Nexo will not modify it.',
  'Ya hay otro complemento en {}.': 'There is already another plugin in {}.',
  'Este agente no admite Puente desde Nexo.': 'This agent does not support Puente from Nexo.',
  'No se encontró Claude Code.': 'Claude Code was not found.',
  'Claude Code no pudo cambiar su lista de servidores.': 'Claude Code could not change its server list.',
  'Claude Code no ha guardado el cambio.': 'Claude Code did not save the change.',
  'La ruta de tu carpeta de usuario tiene caracteres que los agentes no admiten.':
    'Your user folder path has characters that the agents do not support.',
  'Windows no ha permitido abrir Puente. No se ha cambiado nada.':
    'Windows did not allow Puente to open. Nothing was changed.',
  'Sesión cerrada.': 'Session closed.',
  'El bloque ya no está disponible.': 'The block is no longer available.',
  'No se pudo leer el historial local.': 'The local history could not be read.',
  'No hay datos para exportar.': 'There is no data to export.',
  'Escribe la ruta completa, por ejemplo C:\\dev.': 'Enter the full path, for example C:\\dev.',
  'No se encuentra esa carpeta.': 'That folder cannot be found.',
  'No tienes permiso para abrir esa carpeta.': 'You do not have permission to open that folder.',
  'No se pudo abrir la carpeta. {}': 'The folder could not be opened. {}',
  'La comparación no es válida.': 'The comparison is not valid.',
  'No se pudo crear la carpeta en Documentos.': 'The folder could not be created in Documents.',
  'El resultado es demasiado grande para guardarlo.': 'The result is too large to save.',
  'La comparación ya no existe.': 'The comparison no longer exists.',
  'No se pudo sustituir la versión. Cierra los programas que la usen.':
    'The version could not be replaced. Close any programs using it.',
  'La carpeta no es de Nexo.': 'The folder does not belong to Nexo.',
  'No se pudo borrar. Cierra los programas que la usen.':
    'It could not be deleted. Close any programs using it.',
  'Solo se pueden abrir páginas web.': 'Only web pages can be opened.',
  'El archivo ya no está en su carpeta.': 'The file is no longer in its folder.',
  'La sesión no es válida.': 'The session is not valid.',
  'La comparación ya no está en su carpeta.': 'The comparison is no longer in its folder.',
  'Escribe el nombre del proyecto.': 'Enter the project name.',
  'El nombre no puede contener < > : " / \\ | ? *': 'The name cannot contain < > : " / \\ | ? *',
  'El nombre no puede acabar en punto.': 'The name cannot end with a full stop.',
  'El nombre es demasiado largo.': 'The name is too long.',
  'Escribe la ubicación completa, por ejemplo C:\\dev.': 'Enter the full location, for example C:\\dev.',
  'La ubicación no existe o no está disponible.': 'The location does not exist or is not available.',
  'Ya existe «{}» en esa ubicación.': '“{}” already exists in that location.',
  'No se pudo crear la carpeta. {}': 'The folder could not be created. {}',
  'El encargo no es válido.': 'The task is not valid.',
  'El proyecto es demasiado grande para mostrarlo.': 'The project is too large to show.',
  'El proyecto supera los 512 KiB.': 'The project is over 512 KiB.',
  'Falta el cierre de un archivo o el modelo superó los 64 archivos.':
    'A file was not closed or the model went over 64 files.',
  'El modelo cerró un archivo sin indicar su ruta.': 'The model closed a file without giving its path.',
  'El modelo dejó una ruta o un cierre de archivo incompleto.':
    'The model left a path or a file ending incomplete.',
  'El último archivo está incompleto. Prueba con un proyecto más pequeño.':
    'The last file is incomplete. Try a smaller project.',
  'El modelo no devolvió archivos con el formato de proyecto. Puedes copiar su respuesta o reintentar.':
    'The model did not return files in the project format. You can copy its response or retry.',
  'Solo se admiten archivos de texto de hasta 512 KiB en conjunto.':
    'Only text files of up to 512 KiB in total are supported.',
  'Una ruta del proyecto no es segura o válida para Windows. Revisa la respuesta antes de copiarla.':
    'A project path is unsafe or not valid on Windows. Check the response before copying it.',
  'El proyecto contiene rutas duplicadas.': 'The project contains duplicate paths.',
  'Un archivo y una carpeta comparten la misma ruta.': 'A file and a folder share the same path.',
  'No se pudo crear una subcarpeta del proyecto.': 'A project subfolder could not be created.',
  'No se pudo crear el archivo. Revisa los nombres y la longitud de las rutas.':
    'The file could not be created. Check the names and the length of the paths.',
  'El proveedor se cerró antes de tiempo.': 'The provider closed too early.',
  'No se pudieron aislar las instrucciones globales de Codex. Windows debe permitir enlaces simbólicos en el perfil. No se envió la consulta.':
    'The global Codex instructions could not be isolated. Windows must allow symbolic links in your profile. The request was not sent.',
  'No se pudo preparar la carpeta temporal del agente.':
    "The agent's temporary folder could not be prepared.",
  'No se ha podido abrir la CLI del proveedor.': "The provider's CLI could not be opened.",
  'No se ha podido supervisar el proceso del proveedor.':
    "The provider's process could not be supervised.",
  'No hay entrada para la CLI.': 'There is no input for the CLI.',
  'No hay salida de la CLI.': 'There is no output from the CLI.',
  'No se pudo leer el estado de la CLI.': 'The CLI status could not be read.',
  'El proveedor no aceptó la petición.': 'The provider did not accept the request.',
  'Abre Kimi Code en la terminal, usa /login y pulsa «Detectar de nuevo».':
    'Open Kimi Code in the terminal, use /login and click “Detect again”.',
  'Warp necesita un perfil sin permisos de herramientas. Indica su ID en NEXO_WARP_PROFILE.':
    'Warp needs a profile without tool permissions. Set its ID in NEXO_WARP_PROFILE.',
  'CLI instalada. No se pudo leer el catálogo. Comprueba la sesión y pulsa «Detectar de nuevo».':
    'CLI installed. The catalogue could not be read. Check that you are signed in and click “Detect again”.',
  'Ha cambiado el modelo de DeepSeek Harness. Vuelve a detectar los modelos.':
    'The DeepSeek Harness model has changed. Detect the models again.',
  'Configura un perfil de texto de Warp.': 'Set up a Warp text profile.',
  'No se pudo comprobar el perfil de DeepSeek Harness.':
    'The DeepSeek Harness profile could not be checked.',
  'Falta el modelo predeterminado de DeepSeek Harness.':
    'The default DeepSeek Harness model is missing.',
  'Se encontró el archivo GGUF. Añade llama-server.exe de llama.cpp al PATH para usarlo.':
    'The GGUF file was found. Add llama-server.exe from llama.cpp to PATH to use it.',
  'El servicio local no ofrece un catálogo compatible.':
    'The local service does not offer a compatible catalogue.',
  'El servidor local no respondió a tiempo.': 'The local server did not respond in time.',
  'El modelo ya no está en ese servidor local. Actualiza el catálogo.':
    'The model is no longer on that local server. Refresh the catalogue.',
  'Falta el GGUF o una de sus partes. Vuelve a detectar los modelos.':
    'The GGUF or one of its parts is missing. Detect the models again.',
  'No se pudo iniciar el servidor local privado.': 'The private local server could not be started.',
  'No se encontró llama.cpp.': 'llama.cpp was not found.',
  'No se pudo abrir llama-server.exe.': 'llama-server.exe could not be opened.',
  'No se pudo supervisar llama.cpp.': 'llama.cpp could not be supervised.',
  'llama.cpp no pudo cargar el modelo. Comprueba la memoria libre, los archivos y la versión del motor.':
    'llama.cpp could not load the model. Check the free memory, the files and the engine version.',
  'llama.cpp tardó más de cuatro minutos en cargar el modelo.':
    'llama.cpp took more than four minutes to load the model.',
  'No responde el servidor de modelos de este equipo.':
    'The model server on this computer is not responding.',
  'El servidor local no respondió.': 'The local server did not respond.',
  'El servidor local rechazó la petición (HTTP {}). Comprueba el modelo y el tamaño del contexto.':
    'The local server rejected the request (HTTP {}). Check the model and the context size.',
  'Catálogo demasiado grande.': 'Catalogue too large.',
  'Ollama tardó demasiado al comprobar el modelo.': 'Ollama took too long to check the model.',
  'Ollama no confirmó que el modelo genere texto en este equipo. Actualiza el catálogo.':
    'Ollama did not confirm that the model generates text on this computer. Refresh the catalogue.',
  'Catálogo no disponible.': 'Catalogue not available.',
  'El proveedor superó el límite de datos.': 'The provider went over the data limit.',
  'El proveedor envió un evento demasiado grande.': 'The provider sent an event that is too large.',
  'La respuesta supera los 512 KiB. Divide la tarea.': 'The response is over 512 KiB. Split the task.',
  'El proveedor no devolvió eventos JSON válidos.': 'The provider did not return valid JSON events.',
  'OpenCode no completó la respuesta de texto.': 'OpenCode did not complete the text response.',
  'El modelo local no completó la respuesta. Acorta la tarea o el contexto.':
    'The local model did not complete the response. Shorten the task or the context.',
  'Se interrumpió la respuesta del proveedor. Inténtalo otra vez.':
    "The provider's response was interrupted. Try again.",
  'El proveedor terminó sin devolver texto.': 'The provider finished without returning any text.',
  'Falta iniciar sesión en la CLI del proveedor. Hazlo desde la terminal y vuelve a intentarlo.':
    "You need to sign in to the provider's CLI. Do it from the terminal and try again.",
  'Se alcanzó un límite de uso. Elige otro modelo o espera a que se renueve la cuota.':
    'A usage limit was reached. Choose another model or wait for the quota to renew.',
  'Este modelo no está disponible en tu cuenta. Selecciona otro.':
    'This model is not available in your account. Select another.',
  'La CLI no admite las opciones necesarias. Actualiza el proveedor en el equipo.':
    'The CLI does not support the required options. Update the provider on this computer.',
  'El proveedor no pudo completar la tarea. Revisa la conexión y la sesión o cambia de modelo.':
    'The provider could not complete the task. Check your connection and sign-in, or switch models.',
  'Escribe una tarea para el agente.': 'Enter a task for the agent.',
  'La tarea supera los 16 KiB. Acorta el mensaje.': 'The task is over 16 KiB. Shorten the message.',
  'El adjunto supera los 32 KiB. Selecciona menos texto.':
    'The attachment is over 32 KiB. Select less text.',
  'El contexto es demasiado largo. Abre otra conversación.':
    'The context is too long. Start another conversation.',
  'Revisión de cambios': 'Reviewing changes',
  'Diagnóstico de un fallo': 'Diagnosing a failure',
  'Planificación y diseño': 'Planning and design',
  'Desarrollo de código': 'Writing code',
  'Uso de la terminal': 'Using the terminal',
  'Continuación de la consulta anterior': 'Follow-up to the previous question',
  'El modelo elegido no está disponible. Actualiza los proveedores o elige otro modelo.':
    'The chosen model is not available. Refresh the providers or choose another model.',
  'No hay modelos disponibles para esta selección. Comprueba los proveedores en Ajustes.':
    'No models are available for this selection. Check the providers in Settings.',
  'Prioriza la rapidez': 'Prioritises speed',
  'Prioriza el razonamiento': 'Prioritises reasoning',
  'La lista de sesiones no es válida.': 'The session list is not valid.',
  'Dimensiones de consola inválidas.': 'Invalid console dimensions.',
  'Intérprete no disponible.': 'Shell not available.',
  'Indica una carpeta absoluta que exista.': 'Enter an absolute folder that exists.',
  'La sesión ya existe.': 'The session already exists.',
  'Cierra una sesión para abrir otra. Se permiten 16 a la vez.':
    'Close a session to open another. Up to 16 are allowed at once.',
  'ConPTY no ha podido crear la consola.': 'ConPTY could not create the console.',
  'No se ha podido iniciar el intérprete.': 'The shell could not be started.',
  'Se cerró la sesión durante el inicio.': 'The session was closed while starting.',
  'La consola no admite más entrada por ahora.': 'The console cannot take any more input right now.',
  'Sesión finalizada.': 'Session ended.',
  'Ya no hay una versión nueva para abrir.': 'There is no longer a new version to open.',
  'No se pudo abrir la versión nueva.': 'The new version could not be opened.',
  'La firma de la versión publicada no es válida.':
    'The signature of the published version is not valid.',
  'La versión publicada no es válida.': 'The published version is not valid.',
  'No hay una descarga para este equipo.': 'There is no download for this computer.',
  'La descarga no coincide con la versión publicada.':
    'The download does not match the published version.',
  'No se pudo extraer la versión nueva.': 'The new version could not be extracted.',
  'El ejecutable descargado no es la versión publicada.':
    'The downloaded program is not the published version.',
  'Windows no permite abrir la versión nueva. Se mantiene la actual.':
    'Windows does not allow the new version to open. The current one is kept.',
  'La versión nueva no arranca. Se mantiene la actual.':
    'The new version does not start. The current one is kept.',
  'La versión nueva no responde. Se mantiene la actual.':
    'The new version does not respond. The current one is kept.',
  'No se puede escribir en la carpeta de Nexo.': "Nexo's folder cannot be written to.",
  'No se pudo recuperar la versión anterior.': 'The previous version could not be recovered.',
  'No se pudo descargar la actualización de GitHub.': 'The update could not be downloaded from GitHub.',
  'La descarga es demasiado grande.': 'The download is too large.',
  'Ruta sin carpeta.': 'Path without a folder.',
  'Windows reserva ese nombre. Elige otro.': 'Windows reserves that name. Choose another.',
  'Cada proyecto debe tener entre 1 y 64 archivos.': 'Each project must have between 1 and 64 files.',
  'No se pudo restringir el perfil de DeepSeek Harness.':
    'The DeepSeek Harness profile could not be restricted.',
  'Versión incompatible de DeepSeek Harness.': 'Incompatible version of DeepSeek Harness.',
  'Consulta general': 'General question',
  'Modelo fijado manualmente': 'Model set manually',
  'Equilibra tiempo y capacidad': 'Balances time and capability',
  'Agente fijado manualmente': 'Agent set manually',
  'Entrada demasiado larga.': 'Input too long.',
  'Solo se pueden abrir enlaces HTTP o HTTPS válidos sin credenciales.':
    'Only valid HTTP or HTTPS links without credentials can be opened.',
  'La ventana ya no está disponible.': 'The window is no longer available.',
  'No se pudo abrir el enlace en el navegador predeterminado.':
    'The link could not be opened in the default browser.',
  'Windows no pudo abrirlo.': 'Windows could not open it.',
}
// Endings that the router adds to the reason for its choice.
export const endings: Record<string, string> = {
  ' con el historial local de errores y tiempos': ', using the local history of errors and times',
  ' y las valoraciones de este agente': ', plus the ratings for this agent',
  ' y una segunda opinión de otro proveedor': ', with a second opinion from another provider',
}
