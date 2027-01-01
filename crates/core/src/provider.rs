use crate::contract::ApiError;
use crate::registry::Registry;
use serde_json::{json, Value};
use std::fs;
use std::io::Read;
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
    module: &crate::registry::ModuleRecord,
    provider: &crate::manifest::Provider,
    capability: &str,
    method: &str,
    args: &[String],
    control: Option<&crate::tasks::Control>,
) -> Result<Value, ApiError> {
    let provider_module = &module.id;
    let module_dir = &module.dir;
    let timeout = timeout_from_provider(provider);
    let resolve = |name: &str| {
        crate::manifest::module_file(module_dir, name).ok_or_else(|| {
            ApiError::new("provider_not_found", format!("missing or external module file: {name}"))
        })
    };
    let transport = provider.transport.as_deref().unwrap_or("exec");
    let mut command = if transport == "app_process" {
        let class = provider.class.as_deref().ok_or_else(|| {
            ApiError::new("invalid_provider", "app_process provider requires class")
        })?;
        let classpath = provider.classpath.as_deref().ok_or_else(|| {
            ApiError::new("invalid_provider", "app_process provider requires classpath")
        })?;
        let classpath_path = resolve(classpath)?;
        let mut value = Command::new("app_process");
        value.arg("/system/bin").arg(class).env("CLASSPATH", classpath_path);
        value
    } else if transport == "exec" {
        let path = resolve(provider.entry.as_deref().unwrap_or("bin/chiribana-provider"))?;
        let entry_path = &path;
        let metadata = fs::metadata(entry_path).map_err(|error| {
            ApiError::new(
                "provider_not_found",
                format!("cannot read {}: {error}", entry_path.display()),
            )
        })?;
        if !metadata.is_file() {
            return Err(ApiError::new("provider_not_found", "entry must be a file"));
        }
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
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    if let Ok(binary) = std::env::current_exe() {
        command.env("CHIRIBANA_API_BINARY", binary);
    }
    // Nested calls must not inherit another module's declared privileges.
    if std::env::var_os("CHIRIBANA_CALLER").is_some() || module.manifest.imports.is_some() {
        command.env("CHIRIBANA_CALLER", provider_module);
    }
    command.env_remove("CHIRIBANA_PROVIDER_SERVICE");
    if let Some(service) = provider.binder_service.as_deref() {
        command.env("CHIRIBANA_PROVIDER_SERVICE", service);
    }

    command.env_remove("CHIRIBANA_TASK_ID");
    if let Some(c) = control {
        c.check()?;
        if !c.dispatching {
            command.env("CHIRIBANA_TASK_ID", c.id.to_string());
        }
    }
    let mut child =
        command.spawn().map_err(|error| ApiError::new("provider_failed", error.to_string()))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| ApiError::new("provider_failed", "stdout unavailable"))?;
    let (writer, reader) = std::sync::mpsc::sync_channel(1);
    let start = std::time::Instant::now();
    thread::spawn(move || {
        let mut data = Vec::new();
        let mut input = stdout;
        let result = input.by_ref().take(MAX_OUTPUT as u64 + 1).read_to_end(&mut data);
        if data.len() > MAX_OUTPUT {
            let _ = std::io::copy(&mut input, &mut std::io::sink());
        }
        let _ = writer.send(result.map(|_| data));
    });

    let waited = (|| loop {
        if let Some(c) = control {
            c.check()?;
        }
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(ApiError::new(
                "provider_timeout",
                format!("{capability}.{method} timed out"),
            ));
        }
        let slice =
            if control.is_some() { remaining.min(Duration::from_millis(100)) } else { remaining };
        if let Some(status) = child
            .wait_timeout(slice)
            .map_err(|e| ApiError::new("provider_failed", e.to_string()))?
        {
            return Ok(status);
        }
    })();
    let status = waited.inspect_err(|_| {
        let _ = child.kill();
        let _ = child.wait();
    })?;
    let output = loop {
        let remaining = timeout.saturating_sub(start.elapsed());
        let slice =
            if control.is_some() { remaining.min(Duration::from_millis(100)) } else { remaining };
        match reader.recv_timeout(slice) {
            Ok(result) => {
                break result.map_err(|e| ApiError::new("provider_failed", e.to_string()))?
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(ApiError::new("provider_failed", "stdout reader stopped"))
            }
            Err(_) if start.elapsed() >= timeout => {
                return Err(ApiError::new("provider_timeout", "provider stdout did not close"))
            }
            Err(_) => {
                if let Some(c) = control {
                    c.check()?;
                }
            }
        }
    };
    if output.len() > MAX_OUTPUT {
        return Err(ApiError::new("provider_output_too_large", "provider output exceeded 256 KiB"));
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
        return Err(ApiError::new("invalid_provider_response", "provider apiVersion must be 1"));
    }
    let ok = envelope.get("ok").and_then(Value::as_bool).ok_or_else(|| {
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

    crate::contracts::output(provider, method, &envelope)?;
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
    let selection = crate::governance::route(registry, caller, capability, Some(method), None)?
        .ok_or_else(|| {
            ApiError::new("capability_unavailable", format!("no provider for {capability}"))
        })?;
    call_module_capability(registry, &selection.provider.module, capability, method, args)
}

/// Explicit, bounded, zero-argument query. Validate every item before starting.
pub fn query(registry: &Registry, requests: &str) -> Result<Value, ApiError> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Request {
        module: String,
        capability: String,
        method: String,
    }
    let requests: Vec<Request> = serde_json::from_str(requests)
        .map_err(|e| ApiError::new("invalid_arguments", e.to_string()))?;
    if !(1..=16).contains(&requests.len()) {
        return Err(ApiError::new("invalid_arguments", "expected 1..16 queries"));
    }
    for r in &requests {
        let provider = registry
            .module(&r.module)
            .filter(|m| m.valid)
            .and_then(|m| m.provides.get(&r.capability));
        if !provider.is_some_and(|p| p.queries.contains(&r.method)) {
            return Err(ApiError::new(
                "query_not_allowed",
                format!("{}: {}.{}", r.module, r.capability, r.method),
            ));
        }
    }
    let results: Vec<_> = requests.into_iter().map(|r| {
        match call_module_capability(registry,&r.module,&r.capability,&r.method,&[]) {
            Ok(data) => json!({"ok":true,"data":data}),
            Err(error) => json!({"ok":false,"module":r.module,"capability":r.capability,"method":r.method,"error":error}),
        }
    }).collect();
    Ok(json!({"results":results}))
}

pub fn call_module_capability(
    registry: &Registry,
    module_id: &str,
    capability: &str,
    method: &str,
    args: &[String],
) -> Result<Value, ApiError> {
    controlled(registry, module_id, capability, method, args, None)
}

pub(crate) fn controlled(
    registry: &Registry,
    module_id: &str,
    capability: &str,
    method: &str,
    args: &[String],
    control: Option<&crate::tasks::Control>,
) -> Result<Value, ApiError> {
    let module = registry.module(module_id).ok_or_else(|| {
        ApiError::new("module_not_found", format!("module not found: {module_id}"))
    })?;
    if !module.valid {
        return Err(ApiError::new("module_invalid", format!("module is not valid: {module_id}")));
    }
    let provider = module.manifest.provides.get(capability).ok_or_else(|| {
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
    crate::contracts::input(provider, method, args)?;
    let start = std::time::Instant::now();
    let result = invoke_provider(registry, module, provider, capability, method, args, control);
    let operation = match provider.transport.as_deref() {
        Some("app_process") => "provider:app_process",
        _ => "provider:exec",
    };
    crate::metrics::record(operation, start, &result);
    result
}
