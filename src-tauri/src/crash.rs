use std::io::Write;
use std::path::PathBuf;

/// Rutas donde se escribe el log de fallos: junto al ejecutable y en %TEMP%.
pub fn crash_log_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("crash.log"));
        }
    }
    paths.push(std::env::temp_dir().join("optideck_crash.log"));
    paths
}

/// Añade una entrada al crash.log (ambas ubicaciones). Nunca entra en pánico.
pub fn write_crash_report(report: &str) {
    for path in crash_log_paths() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(report.as_bytes());
        }
    }
}

fn unix_ts() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Registra un error fatal no-panic (p. ej. fallo al arrancar Tauri).
pub fn log_fatal(context: &str, err: &str) {
    write_crash_report(&format!("[{}] ERROR FATAL en {context}: {err}\n\n", unix_ts()));
}

/// Instala un `panic::set_hook` que escribe mensaje, ubicación exacta, hilo y backtrace.
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "desconocida".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "<payload no textual>".to_string()
        };
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("<sin nombre>").to_string();
        let backtrace = std::backtrace::Backtrace::force_capture();

        write_crash_report(&format!(
            "[{}] PANIC en hilo '{thread_name}'\nMensaje: {payload}\nUbicación: {location}\nBacktrace:\n{backtrace}\n\n",
            unix_ts()
        ));
    }));
}
