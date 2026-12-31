use chiribana_config::{settings_schema, values_or_defaults, Setting};
use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::{ModuleRecord, Registry};
use serde_json::{json, Value};

fn page_header(title: &str, subtitle: &str) -> Value {
    json!({"kind": "page-header", "title": title, "subtitle": subtitle})
}

fn submenu(id: &str, label: &str, page: &str) -> Value {
    json!({
        "id": id,
        "widget": "submenu",
        "label": label,
        "page": page,
    })
}

fn module_item(module: &ModuleRecord) -> Value {
    submenu(
        &format!("{}:home", module.id),
        &module.name,
        &format!("{}:home", module.id),
    )
}

pub fn get(registry: &Registry, group_id: &str, page: &str) -> Result<Value, ApiError> {
    let group = registry
        .group(group_id)
        .ok_or_else(|| ApiError::new("group_not_found", format!("group not found: {group_id}")))?;
    if page.is_empty() {
        let items: Vec<Value> = group
            .members
            .iter()
            .filter_map(|id| registry.module(id))
            .map(module_item)
            .collect();
        return Ok(json!({
            "group": group_id,
            "page": "",
            "sections": [
                page_header(&group.title, &group.description),
                {
                    "id": format!("{group_id}:members"),
                    "title": "模块",
                    "items": items,
                }
            ]
        }));
    }

    let (module_id, page_name) = page
        .split_once(':')
        .ok_or_else(|| ApiError::new("invalid_page", format!("invalid page: {page}")))?;
    if !group.members.iter().any(|id| id == module_id) {
        return Err(ApiError::new(
            "module_not_in_group",
            format!("{module_id} is not a member of {group_id}"),
        ));
    }
    let module = registry
        .module(module_id)
        .ok_or_else(|| ApiError::new("module_not_found", format!("module not found: {module_id}")))?;
    let sections = match page_name {
        "home" => module_home(registry, module),
        "settings" => settings_page(registry, module)?,
        "apps" => apps_page(registry, module)?,
        "logs" => vec![
            page_header("日志", &module.name),
            json!({"id": format!("{module_id}:logs.note"), "title": "日志", "items": [
                {"id": format!("{module_id}:logs.action"), "widget": "note", "label": "日志由 logs 组件提供"}
            ]}),
        ],
        "backup" => vec![
            page_header("备份", &module.name),
            json!({"id": format!("{module_id}:backup.note"), "title": "备份", "items": [
                {"id": format!("{module_id}:backup.action"), "widget": "note", "label": "备份组件"}
            ]}),
        ],
        "update" => vec![
            page_header("更新", &module.name),
            json!({"id": format!("{module_id}:update.note"), "title": "更新", "items": [
                {"id": format!("{module_id}:update.action"), "widget": "note", "label": "更新组件"}
            ]}),
        ],
        _ => return Err(ApiError::new("page_not_found", format!("unknown page: {page}"))),
    };
    Ok(json!({"group": group_id, "page": page, "sections": sections}))
}

fn module_home(registry: &Registry, module: &ModuleRecord) -> Vec<Value> {
    let mut items = Vec::new();
    if settings_schema(registry, &module.id)
        .map(|schema| !schema.fields.is_empty())
        .unwrap_or(false)
    {
        items.push(submenu(
            &format!("{}:settings", module.id),
            "设置",
            &format!("{}:settings", module.id),
        ));
    }
    for (provider, label) in [
        ("apps", "应用"),
        ("logs", "日志"),
        ("backup", "备份"),
        ("update", "更新"),
    ] {
        if module.manifest.provides.contains_key(provider) {
            items.push(submenu(
                &format!("{}:{}", module.id, provider),
                label,
                &format!("{}:{}", module.id, provider),
            ));
        }
    }
    let mut sections = vec![page_header(&module.name, &module.version)];
    if items.is_empty() {
        sections.push(json!({
            "id": format!("{}:home.empty", module.id),
            "title": "模块",
            "items": [{"id": format!("{}:home.note", module.id), "widget": "note", "label": "没有可显示的公共页面"}]
        }));
    } else {
        sections.push(json!({
            "id": format!("{}:home", module.id),
            "title": "功能",
            "items": items,
        }));
    }
    sections
}

fn setting_widget(kind: &str) -> &str {
    match kind {
        "switch" | "select" | "segmented" | "text" | "number" | "multi-select"
        | "string-list" | "package-list" | "object-list" => kind,
        _ => "text",
    }
}

fn settings_page(registry: &Registry, module: &ModuleRecord) -> Result<Vec<Value>, ApiError> {
    let schema = settings_schema(registry, &module.id)?;
    let values = values_or_defaults(registry, &module.id);
    let mut sections = vec![page_header("设置", &module.name)];
    if schema.fields.is_empty() {
        sections.push(json!({
            "id": format!("{}:settings.empty", module.id),
            "title": "设置",
            "items": [{"id": format!("{}:settings.note", module.id), "widget": "note", "label": "该模块没有公共设置项"}]
        }));
        return Ok(sections);
    }

    let groups = group_settings(schema.fields);
    for (group, settings) in groups {
        let items: Vec<Value> = settings
            .into_iter()
            .map(|setting| {
                let value = values
                    .get(&setting.id)
                    .cloned()
                    .unwrap_or(setting.default.clone());
                let mut item = json!({
                    "id": format!("{}:settings.{}", module.id, setting.id),
                    "widget": setting_widget(&setting.kind),
                    "label": setting.label,
                    "value": value,
                });
                if !setting.description.is_empty() {
                    item["description"] = json!(setting.description);
                }
                if !setting.options.is_empty() {
                    item["options"] = json!(setting.options);
                }
                if setting.disabled {
                    item["disabled"] = json!(true);
                }
                if setting.readonly || !schema.writable {
                    item["readonly"] = json!(true);
                }
                if let Some(item_schema) = &setting.item {
                    item["item"] = item_schema.clone();
                }
                if let Some(depends_on) = &setting.depends_on {
                    item["dependsOn"] = json!(depends_on);
                }
                if let Some(item_format) = &setting.item_format {
                    item["itemFormat"] = json!(item_format);
                }
                item
            })
            .collect();
        sections.push(json!({
            "id": format!("{}:settings.{}", module.id, if group.is_empty() { "general" } else { group.as_str() }),
            "title": if group.is_empty() { "通用".to_string() } else { group },
            "items": items,
        }));
    }
    Ok(sections)
}

fn group_settings(settings: Vec<Setting>) -> Vec<(String, Vec<Setting>)> {
    let mut groups: Vec<(String, Vec<Setting>)> = Vec::new();
    for setting in settings {
        let group = setting.group.clone();
        if let Some((_, values)) = groups.iter_mut().find(|(name, _)| name == &group) {
            values.push(setting);
        } else {
            groups.push((group, vec![setting]));
        }
    }
    groups
}

fn apps_page(registry: &Registry, module: &ModuleRecord) -> Result<Vec<Value>, ApiError> {
    let data = call_module_capability(registry, &module.id, "apps", "list", &[])?;
    let data = data.get("data").cloned().unwrap_or(Value::Null);
    let value = data.get("value").cloned().unwrap_or(Value::Array(Vec::new()));
    let mut item = json!({
        "id": format!("{}:apps.list", module.id),
        "widget": "app-list",
        "label": "应用列表",
        "value": value,
        "searchable": true,
        "sortable": true,
    });
    if let Some(states) = data.get("states") {
        item["states"] = states.clone();
    }
    Ok(vec![
        page_header("应用", &module.name),
        json!({
            "id": format!("{}:apps", module.id),
            "title": "应用",
            "items": [item],
        }),
    ])
}
