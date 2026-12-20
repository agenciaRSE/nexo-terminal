use nexo_terminal::router::*;

/// Small, deterministic regression corpus. These examples are acceptance cases, not a held-out model evaluation.
#[test]
fn intent_examples() {
    use Agent::*;
    let cases = [
        (Shell, "¿Cómo cierro el proceso que usa el puerto 3000?"),
        (Shell, "Muéstrame los permisos del directorio actual"),
        (Shell, "Cambia al directorio anterior en bash"),
        (Shell, "¿Qué hace git stash pop?"),
        (Shell, "Dame un comando de PowerShell para ver procesos"),
        (Shell, "How do I unzip this archive?"),
        (Shell, "¿Qué significa el parámetro /a de dir?"),
        (Shell, "Clona este repositorio en la carpeta actual"),
        (Code, "Construye una aplicación de terminal en Rust"),
        (Code, "Build a CLI that converts CSV to JSON"),
        (Code, "Necesito una función para validar un correo"),
        (Code, "Refactoriza esta clase para que no tenga estado"),
        (Code, "Escríbeme un script que detecte archivos duplicados"),
        (Code, "Añade un test de regresión para esta función"),
        (Code, "Convierte esta consulta SQL a Python"),
        (Code, "Genera un componente accesible con TypeScript"),
        (Debug, "npm install falla con EACCES"),
        (
            Debug,
            "El comando no funciona, sale error de acceso denegado",
        ),
        (Debug, "Mi compilación se cuelga al enlazar"),
        (Debug, "PowerShell da el error CommandNotFoundException"),
        (
            Debug,
            "Diagnostica por qué el proceso de Node consume tanta memoria",
        ),
        (Debug, "Mi script de Python no arranca, ¿por qué?"),
        (Debug, "git push: permission denied (publickey)"),
        (Debug, "Fix the failing unit tests in this repository"),
        (Review, "Revisa esta función y busca casos límite"),
        (Review, "Haz una revisión de código centrada en rendimiento"),
        (Review, "Check the diff for regressions"),
        (Review, "Analiza este pull request y busca posibles bugs"),
        (Review, "Quiero una auditoría de la configuración actual"),
        (Review, "Evalúa si hay errores en este script"),
        (Review, "¿Puedes revisar este fragmento de código?"),
        (Review, "Review this code for edge cases"),
        (Plan, "Define la arquitectura de esta aplicación"),
        (Plan, "¿Qué pasos seguirías para migrar un proyecto a Rust?"),
        (Plan, "Propón una estrategia para desplegar sin cortes"),
        (Plan, "Divide este proyecto en fases"),
        (Plan, "Diseña un plan de recuperación"),
        (Plan, "How should we architect this distributed service?"),
        (Plan, "Prepara una hoja de ruta de desarrollo"),
        (Plan, "Plan the next release and include rollback steps"),
        (
            Shell,
            "Escríbeme un comando para ver las conexiones activas",
        ),
        (Shell, "Write a command to list running services"),
        (Shell, "Instala Python en Windows"),
        (Shell, "Crea una carpeta y entra en ella"),
        (Shell, "Dame la orden de Git para deshacer el último commit"),
        (Code, "Añade validación al formulario de registro"),
        (Code, "Desarrolla una app de escritorio"),
        (Code, "Generate a TypeScript module to parse a URL"),
        (Code, "Escribe pruebas unitarias para esta clase"),
        (Code, "Convierte este fragmento a JavaScript"),
        (Debug, "¿Por qué no se inicia el servidor local?"),
        (Debug, "No se puede cargar el módulo de PowerShell"),
        (Debug, "My Python script won't start"),
        (Debug, "La compilación termina con código de salida 127"),
        (Debug, "¿Cómo arreglo el bloqueo al arrancar?"),
        (Review, "Busca defectos en este parche"),
        (Review, "Check this code for security issues"),
        (Review, "Revísame los cambios antes de publicar"),
        (Review, "Dame una segunda opinión sobre este script"),
        (Review, "Haz una revisión de seguridad de mi API"),
        (Plan, "Diseña un sistema distribuido"),
        (Plan, "DISEÑA UNA API MODULAR"),
        (Plan, "Quiero diseñar un servicio con caché"),
        (Plan, "Disen\u{303}a el despliegue del backend"),
        (Plan, "Organiza el desarrollo por etapas"),
    ];
    let mut misses = vec![];
    let models = [Model::new(Provider::Claude, "test", Tier::Standard)];
    for (role, text) in cases {
        let got = route(&Request::new(text), &models, &[]).unwrap().steps[0].agent;
        if got != role {
            misses.push(format!("{role:?} => {got:?}: {text}"))
        }
    }
    assert!(
        misses.is_empty(),
        "{} de {} sin reconocer:\n{}",
        misses.len(),
        cases.len(),
        misses.join("\n")
    );
}
