use crate::contract::ApiError;
use crate::registry::Registry;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use wait_timeout::ChildExt;

const MAX_OUTPUT: usize = 256 * 1024;

fn timeout_from_provider(provider: &crate::manifest::Provider) -> Duration {
    let millis = provider.timeout_ms.unwrap_or(5000).clamp(1000, 60_000);
    Duration::from_millis(millis)
}

fn invoke_provider(
    registry: &Registry,
    entry_path: &Path,
    module_dir: &Path,
    provider: &crate::manifest::Provider,
    provider_module: &str,
    capability: &str,
    method: &str,
    args: &[String],
    timeout: Duration,
) -> Result<Value, ApiError> {
    let transport = provider.transport.as_deref().unwrap_or("exec");
    let mut command = if transport == "app_process" {
        let class = provider
            .class
            .as_deref()
            .ok_or_else(|| ApiError::new("invalid_provider", "app_process provider requires class"))?;
        let classpath = provider
            .classpath
            .as_deref()
            .ok_or_else(|| ApiError::new("invalid_provider", "app_process provider requires classpath"))?;
        let classpath_path = if Path::new(classpath).is_absolute() {
            Path::new(classpath).to_path_buf()
        } else {
            module_dir.join(classpath)
        };
        if !classpath_path.is_file() {
            return Err(ApiError::new(
                "provider_not_found",
                format!("cannot read {}", classpath_path.display()),
            ));
        }
        let mut value = Command::new("app_process");
        value.arg("/system/bin").arg(class).env("CLASSPATH", classpath_path);
        if let Some(service) = provider.binder_service.as_deref() {
            value.env("CHIRIBANA_PROVIDER_SERVICE", service);
        }
        value
    } else if transport == "exec" {
        let metadata = fs::metadata(entry_path).map_err(|error| {
            ApiError::new(
                "provider_not_found",
                format!("cannot read {}: {error}", entry_path.display()),
            )
        })?;
        let executable = {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                metadata.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                true
            }
        };
        let value = if executable {
            Command::new(entry_path)
        } else {
            let mut value = Command::new("sh");
            value.arg(entry_path);
            value
        };
        value
    } else {
        return Err(ApiError::new(
            "invalid_provider",
            format!("unsupported provider transport: {transport}"),
        ));
    };
    command
        .arg(capability)
        .arg(method)
        .args(args)
        .current_dir(module_dir)
        .env("CHIRIBANA_MODULE_ID", provider_module)
        .env("CHIRIBANA_MODULE_DIR", module_dir)
        .env("CHIRIBANA_CAPABILITY", capability)
        .env("CHIRIBANA_METHOD", method)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Ok(binary) = std::env::current_exe() {
        command.env("CHIRIBANA_API_BINARY", binary);
    }
    if let Some(service) = provider.binder_service.as_deref() {
        command.env("CHIRIBANA_PROVIDER_SERVICE", service);
    }

    let mut child = command
        .spawn()
        .map_err(|error| ApiError::new("provider_failed", error.to_string()))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ApiError::new("provider_failed", "stdout unavailable"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| ApiError::new("provider_failed", "stderr unavailable"))?;
    let stdout_handle = thread::spawn(move || {
        let mut reader = stdout;
        let mut data = Vec::new();
        let _ = reader.read_to_end(&mut data);
        data
    });
    let stderr_handle = thread::spawn(move || {
        let mut reader = stderr;
        let mut data = Vec::new();
        let _ = reader.read_to_end(&mut data);
        data
    });

    let status = child
        .wait_timeout(timeout)
        .map_err(|error| ApiError::new("provider_failed", error.to_string()))?;
    let status = match status {
        Some(status) => status,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(ApiError::new(
                "provider_timeout",
                format!("{capability}.{method} timed out"),
            ));
        }
    };
    let output = stdout_handle.join().unwrap_or_default();
    let _ = stderr_handle.join();
    if output.len() > MAX_OUTPUT {
        return Err(ApiError::new(
            "provider_output_too_large",
            "provider output exceeded 256 KiB",
        ));
    }
    if !status.success() {
        return Err(ApiError::new(
            "provider_failed",
            format!("provider exited with status {status}"),
        ));
    }

    let envelope: Value = serde_json::from_slice(&output)
        .map_err(|error| ApiError::new("invalid_provider_response", error.to_string()))?;
    if envelope.get("apiVersion").and_then(Value::as_u64) != Some(1) {
        return Err(ApiError::new(
            "invalid_provider_response",
            "provider apiVersion must be 1",
        ));
    }
    let ok = envelope
        .get("ok")
        .and_then(Value::as_bool)
        .ok_or_else(|| {
            ApiError::new("invalid_provider_response", "provider response has no boolean ok")
        })?;
    if !ok {
        let code = envelope
            .get("error")
            .and_then(|error| error.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("provider_failed");
        let message = envelope
            .get("error")
            .and_then(|error| error.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("provider returned an error");
        return Err(ApiError::new(code, message));
    }

    if let Some(events) = envelope.get("events") {
        crate::events::append_provider_events(registry, provider_module, events)?;
    }

    let data = envelope.get("data").cloned().unwrap_or(Value::Null);
    Ok(json!({
        "capability": capability,
        "method": method,
        "provider": provider_module,
        "data": data,
    }))
}

pub fn call_capability(
    registry: &Registry,
    capability: &str,
    method: &str,
    args: &[String],
    caller: Option<&str>,
) -> Result<Value, ApiError> {
    if let Some(caller_id) = caller {
        let module = registry.module(caller_id).ok_or_else(|| {
            ApiError::new(
                "capability_denied",
                format!("unknown caller module: {caller_id}"),
            )
        })?;
        let allowed = module
            .effective_capabilities
            .iter()
            .any(|value| value == capability)
            || module
                .optional_capabilities
                .iter()
                .any(|value| value == capability);
        if !allowed {
            return Err(ApiError::new(
                "capability_denied",
                format!("{caller_id} is not allowed to call {capability}"),
            ));
        }
    }

    let selection = registry
        .select_provider(capability)?
        .ok_or_else(|| {
            ApiError::new(
                "capability_unavailable",
                format!("no provider for {capability}"),
            )
        })?;
    if !selection.provider.methods.is_empty()
        && !selection.provider.methods.iter().any(|value| value == method)
    {
        return Err(ApiError::new(
            "method_not_allowed",
            format!(
                "provider {} does not expose {capability}.{}",
                selection.provider.module, method
            ),
        ));
    }
    let provider = registry
        .module(&selection.provider.module)
        .and_then(|module| module.manifest.provides.get(capability))
        .ok_or_else(|| ApiError::new("provider_not_found", "provider metadata not found"))?;
    let timeout = timeout_from_provider(provider);
    invoke_provider(
        registry,
        &selection.entry_path,
        &selection.module_dir,
        provider,
        &selection.provider.module,
        capability,
        method,
        args,
        timeout,
    )
}

pub fn call_module_capability(
    registry: &Registry,
    module_id: &str,
    capability: &str,
    method: &str,
    args: &[String],
) -> Result<Value, ApiError> {
    let module = registry
        .module(module_id)
        .ok_or_else(|| ApiError::new("module_not_found", format!("module not found: {module_id}")))?;
    if !module.valid {
        return Err(ApiError::new(
            "module_invalid",
            format!("module is not valid: {module_id}"),
        ));
    }
    let provider = module
        .manifest
        .provides
        .get(capability)
        .ok_or_else(|| {
            ApiError::new(
                "capability_unavailable",
                format!("module {module_id} does not provide {capability}"),
            )
        })?;
    if !provider.methods.is_empty() && !provider.methods.iter().any(|value| value == method) {
        return Err(ApiError::new(
            "method_not_allowed",
            format!("module {module_id} does not expose {capability}.{method}"),
        ));
    }
    let entry = provider
        .entry
        .clone()
        .unwrap_or_else(|| "bin/chiribana-provider".to_string());
    let entry_path = module.dir.join(&entry);
    invoke_provider(
        registry,
        &entry_path,
        &module.dir,
        provider,
        module_id,
        capability,
        method,
        args,
        timeout_from_provider(provider),
    )
}
