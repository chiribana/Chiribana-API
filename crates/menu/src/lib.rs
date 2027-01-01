use chiribana_config::{settings_schema, values, Setting};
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
    submenu(&format!("{}:home", module.id), &module.name, &format!("{}:home", module.id))
}

pub fn get(registry: &Registry, group_id: &str, page: &str) -> Result<Value, ApiError> {
    let group = registry
        .group(group_id)
        .ok_or_else(|| ApiError::new("group_not_found", format!("group not found: {group_id}")))?;
    if page.is_empty() {
        let items: Vec<Value> =
            group.members.iter().filter_map(|id| registry.module(id)).map(module_item).collect();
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
    let module = registry.module(module_id).ok_or_else(|| {
        ApiError::new("module_not_found", format!("module not found: {module_id}"))
    })?;
    let sections = match page_name {
        "home" => module_home(registry, module),
        "settings" => settings_page(registry, module)?,
        "apps" => apps_page(registry, module)?,
        "logs" | "storage" | "backup" | "update" => {
            let title = match page_name {
                "logs" => "日志",
                "storage" => "模块存储",
                "backup" => "备份",
                "update" => "更新",
                _ => unreachable!(),
            };
            let methods =
                module.provides.get(page_name).map(|p| p.methods.as_slice()).unwrap_or_default();
            let keys = module
                .provides
                .get("settings")
                .map(|p| p.transaction_keys.as_slice())
                .unwrap_or_default();
            vec![
                page_header(title, &module.name),
                json!({"id":format!("{module_id}:{page_name}"),"title":title,"items":[{
                    "id":format!("{module_id}:{page_name}.tools"),"widget":"module-tools","tool":page_name,
                    "module":module.id,"methods":methods,"keys":keys
                }]}),
            ]
        }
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
        ("storage", "模块存储"),
        ("logs", "日志"),
        ("backup", "备份"),
        ("update", "更新"),
    ] {
        if matches!(provider, "logs" | "storage")
            || module.manifest.provides.contains_key(provider)
            || (provider == "backup"
                && module.provides.get("settings").is_some_and(|p| !p.transaction_keys.is_empty()))
        {
            items.push(submenu(
                &format!("{}:{}", module.id, provider),
                label,
                &format!("{}:{}", module.id, provider),
            ));
        }
    }
    vec![
        page_header(&module.name, &module.version),
        json!({
            "id":format!("{}:home",module.id),"title":"功能","items":items
        }),
    ]
}

fn setting_widget(kind: &str) -> &str {
    match kind {
        "switch" | "select" | "segmented" | "text" | "number" | "multi-select" | "string-list"
        | "package-list" | "path-list" | "object-list" => kind,
        "integer" => "number",
        "boolean" => "switch",
        _ => "text",
    }
}

fn settings_page(registry: &Registry, module: &ModuleRecord) -> Result<Vec<Value>, ApiError> {
    let schema = settings_schema(registry, &module.id)?;
    let values = values(registry, &module.id)?;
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
                let value = values.get(&setting.id).cloned().unwrap_or(setting.default.clone());
                let mut item = json!({
                    "id": format!("{}:settings.{}", module.id, setting.id),
                    "module":module.id, "key":setting.id, "manual":schema.commit == "manual",
                    "reversible":module.provides["settings"].transaction_keys.contains(&setting.id),
                    "widget": setting_widget(&setting.kind),
                    "label": setting.label,
                    "value": value,
                });
                if let Some(min) = &setting.min {
                    item["min"] = min.clone();
                }
                if let Some(max) = &setting.max {
                    item["max"] = max.clone();
                }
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
    if module.provides.get("settings").is_some_and(|p| !p.transaction_keys.is_empty()) {
        sections.push(json!({"id":format!("{}:history",module.id),"title":"配置历史","items":[{
            "id":format!("{}:settings.history",module.id),"widget":"history",
            "module":module.id,"manual":schema.commit == "manual"
        }]}));
    }
    if schema.commit == "manual"
        && schema.writable
        && module.provides.get("settings").is_some_and(|p| p.methods.iter().any(|m| m == "apply"))
    {
        sections.push(json!({"id":format!("{}:commit",module.id),"title":"提交配置","items":[{
            "id":format!("{}:settings.apply",module.id),"widget":"action",
            "action":"apply","module":module.id,"label":"应用更改","requiresConfirmation":true
        }]}));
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
