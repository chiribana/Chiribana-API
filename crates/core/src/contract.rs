use serde::Serialize;
use serde_json::Value;
use std::io::Write;

pub const API_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

#[derive(Debug, Serialize)]
struct Envelope<'a> {
    #[serde(rename = "apiVersion")]
    api_version: u32,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<&'a Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a ApiError>,
}

pub fn write_data(data: &Value) {
    let envelope = Envelope {
        api_version: API_VERSION,
        ok: true,
        data: Some(data),
        error: None,
    };
    write_envelope(&envelope);
}

pub fn write_error(error: &ApiError) {
    let envelope = Envelope {
        api_version: API_VERSION,
        ok: false,
        data: None,
        error: Some(error),
    };
    write_envelope(&envelope);
}

fn write_envelope(envelope: &Envelope<'_>) {
    let text = serde_json::to_string(envelope).unwrap_or_else(|_| {
        "{\"apiVersion\":1,\"ok\":false,\"error\":{\"code\":\"serialize_failed\",\"message\":\"failed to serialize response\"}}".to_string()
    });
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.write_all(b"\n");
}
