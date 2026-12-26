use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
pub struct LogEvent {
    pub level: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

/// Emite una línea de log simple al frontend (evento `opti-log`).
pub fn emit_log(app: &AppHandle, level: &str, message: impl Into<String>) {
    let _ = app.emit(
        "opti-log",
        LogEvent {
            level: level.to_string(),
            message: message.into(),
            code: None,
            params: None,
        },
    );
}

/// Emite una línea de log estructurada (`code` + `params`) para traducción en vivo ES/EN.
pub fn emit_log_i18n(
    app: &AppHandle,
    level: &str,
    code: &str,
    params: Value,
    fallback: impl Into<String>,
) {
    let _ = app.emit(
        "opti-log",
        LogEvent {
            level: level.to_string(),
            message: fallback.into(),
            code: Some(code.to_string()),
            params: Some(params),
        },
    );
}
