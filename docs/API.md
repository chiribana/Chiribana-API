# Chiribana API 命令参考

API 二进制：

```text
/data/adb/modules/chiribana_api/bin/chiribana-api
```

调用形式：

```sh
chiribana-api <command> [arguments...]
```

所有命令都输出一行 JSON envelope。

## 返回格式

成功：

```json
{
  "apiVersion": 1,
  "ok": true,
  "data": {}
}
```

失败：

```json
{
  "apiVersion": 1,
  "ok": false,
  "error": {
    "code": "invalid_arguments",
    "message": "module id is required"
  }
}
```

失败时没有 `data` 字段；成功时没有 `error` 字段。

## 核心命令

### system.info

```sh
chiribana-api system.info
```

返回 API 模块信息：

```json
{
  "name": "Chiribana API",
  "version": "v0.1",
  "versionCode": 1,
  "apiVersion": 1,
  "root": true
}
```

`version` 和 `versionCode` 来自 API 模块的 `module.prop`。

### modules.list

```sh
chiribana-api modules.list
```

返回所有带 `chiribana.json`（或 `bin/chiribana.json`）的模块：

```json
{
  "modules": [
    {
      "id": "example_module",
      "name": "Example Module",
      "version": "1.0.0",
      "versionCode": 1,
      "groups": ["chiribana:group.hide"],
      "requires": [],
      "optionalRequires": [],
      "provides": {},
      "valid": true,
      "errors": [],
      "warnings": [],
      "effectiveCapabilities": [],
      "optionalCapabilities": []
    }
  ]
}
```

字段说明：

```text
id                    模块 manifest id
name                  模块显示名
version               模块版本
versionCode           模块版本代码
groups                声明的 group
requires              硬性 capability 依赖
optionalRequires      可选 capability 依赖
conflicts             冲突声明（capability 或 module id）
provides              capability 到 provider 的映射
valid                 manifest 和硬依赖是否有效
errors                manifest / 依赖错误
warnings              group、id 目录不一致、可选依赖缺失等警告
effectiveCapabilities 实际可用的 capability 集合
optionalCapabilities  可选 capability 集合
```

### modules.get

```sh
chiribana-api modules.get <module>
```

返回单个模块记录。模块不存在时返回 `module_not_found`。

### groups.list

```sh
chiribana-api groups.list
```

返回内置 group 及成员：

```json
{
  "groups": [
    {
      "id": "chiribana:group.storage",
      "api": 1,
      "title": "存储",
      "description": "FUSE 存储路径隐藏与存储规则",
      "order": 20,
      "capabilities": ["settings", "apps", "runtime", "probe", "logs", "update", "backup"],
      "members": ["example_module"]
    }
  ]
}
```

### groups.get

```sh
chiribana-api groups.get <group>
```

返回指定 group 的定义和成员。不存在时返回 `group_not_found`。

### capabilities.list

```sh
chiribana-api capabilities.list [domain]
```

返回能力目录。`domain` 省略时为 `tee`。内置目录之外，模块可以通过 manifest 的 `capabilityCatalog` 字段提供自己的目录文件：

```json
{
  "capabilityCatalog": "capabilities.example.json"
}
```

API 会从模块目录读取这个文件，并按 `domain` 匹配查询。目录文件格式与其他 capability catalog 相同，但具体 domain、capability、authority 和 methods 由模块自己声明。

示例：

```json
{
  "api": 1,
  "domain": "tee",
  "capabilities": [
    {
      "id": "tee.keybox",
      "description": "Keybox 发现、读取、校验和替换",
      "authority": "example_module",
      "methods": ["discover", "read", "validate", "replace"]
    }
  ]
}
```

## Provider 命令

### provider.call

```sh
chiribana-api provider.call <module> <capability> <method> [args...]
```

直接调用指定模块的 provider。适用于模块级操作，不进行全局 provider 选择。

成功结果：

```json
{
  "capability": "settings",
  "method": "values",
  "provider": "example_module",
  "data": {}
}
```

provider 成功响应可以携带 `events`，由 API Core 校验 `events.emits` 后写入事件队列。`events` 不改变 `data` 结构。事件项可以附带 `idempotencyKey` 进行去重。

### capability.resolve

```sh
chiribana-api capability.resolve <capability>
```

返回候选 provider 和选中的 provider：

```json
{
  "capability": "tee.keybox",
  "providers": [
    {
      "module": "example_module",
      "capability": "tee.keybox",
      "priority": 100,
      "methods": ["read", "validate", "replace"],
      "entry": "bin/chiribana-provider",
      "available": true
    }
  ],
  "selected": {
    "module": "example_module",
    "methods": ["read", "validate", "replace"],
    "priority": 100,
    "entry": "bin/chiribana-provider",
    "version": "1.0.0",
    "description": "Example capability"
  }
}
```

没有 provider 时 `selected` 为 `null`；多个相同优先级 provider 可能返回 `ambiguous`。provider 的 `version` 和 `description` 会出现在 `providers` 与 `selected` 字段中。

### capability.call

```sh
chiribana-api capability.call <capability> <method> [args...]
```

按 capability 自动选择 provider 并调用。可通过 `CHIRIBANA_CALLER=<module>` 指定调用方进行权限检查。

## 公共组件命令

### 配置

```sh
chiribana-api config.schema <module>
chiribana-api config.values <module>
chiribana-api config.set <module> <key> <value>
chiribana-api config.apply <module>
chiribana-api config.applied <module>
chiribana-api config.restoreDefaults <module>
```

- `config.schema` 返回 `settings` provider 的 schema。
- `config.values` 调用模块的 `settings.values`。
- `config.set` 调用模块的 `settings.set`。
- `config.apply` 调用模块的 `settings.apply`。
- `config.applied` 调用模块的 `settings.applied`。
- `config.restoreDefaults` 调用模块的 `settings.restoreDefaults`。

`settings` schema 可以通过 `commit`/`applied_method` 描述 draft/apply/applied 生命周期。

### 菜单

```sh
chiribana-api menu.get <group> [page]
```

`page` 为空时返回 group 的模块列表；`page` 为 `<module>:home` 时返回模块首页结构。支持页面类型：

```text
<module>:home
<module>:settings
<module>:apps
<module>:logs
<module>:backup
<module>:update
```

菜单是通用结构的描述，不执行模块业务操作。

### 应用

```sh
chiribana-api apps.list <module>
chiribana-api apps.detail <module> <package>
```

调用模块的 `apps.list` / `apps.detail` provider。

### 状态

```sh
chiribana-api status.get <module>
```

调用模块的 `status.get` provider。

### 日志

```sh
chiribana-api logs.read <module> [args...]
chiribana-api logs.clear <module>
```

调用模块的 `logs.read` / `logs.clear` provider。

### 备份与恢复

```sh
chiribana-api backup.export <module> [args...]
chiribana-api backup.restore <module> [args...]
```

调用模块的 `backup.export` / `backup.restore` provider。

### 更新

```sh
chiribana-api update.check <module>
```

调用模块的 `update.check` provider。更新检查结果由模块自己决定，API 不写死远程地址。

## 事件命令

```sh
chiribana-api events.emit <module> <event> [json-payload]
chiribana-api events.poll <module> [args...]
chiribana-api events.queue [since]
chiribana-api events.dispatch
```

- `events.emit` 只允许模块发送 manifest 中 `events.emits` 声明的事件。
- `events.poll` 调用指定模块的 `events.poll` provider。
- `events.queue` 返回序号大于 `since` 的事件记录。
- `events.dispatch` 将未投递事件发送给声明监听该事件的模块；模块可在 manifest 的 `events.priorities` 中按事件设置优先级，优先级高的先接收。
- `events.ack <seq>`（别名 `events.confirm`）确认已投递事件。
- `events.retry <seq>` 清除未确认事件的投递状态，重新 dispatch。
- 事件记录包含 `attempts`、`delivered`、`confirmed`。

事件存储路径默认是：

```text
/data/adb/chiribana/events.json
```

## 调试命令

```sh
chiribana-api debug.group <group>
```

返回指定 group 的内部定义。此命令不要求 root。

## 环境变量

```text
CHIRIBANA_API_DIR       API 模块目录
CHIRIBANA_MODULES_DIR   KernelSU 模块目录，默认 /data/adb/modules
CHIRIBANA_EVENTS_FILE   事件存储文件
CHIRIBANA_CALLER        capability.call 的调用模块 ID
```

## 权限

以下命令要求 root：

```text
modules.list / modules.get
groups.list / groups.get
config.*
menu.get
apps.*
status.get
logs.*
backup.*
update.check
events.*
provider.call
capability.resolve / capability.call
```

不要求 root 的命令：

```text
system.info
capabilities.list
debug.group
```


## Hook extension points

模块可以在 manifest 中声明 hook 绑定：

```json
{
  "hooks": [
    {
      "point": "example.before_update",
      "capability": "example.hooks",
      "method": "beforeUpdate",
      "priority": 100
    }
  ]
}
```

API 提供：

```sh
chiribana-api hooks.list
chiribana-api hooks.invoke <point> '<payload-json>'
```

`hooks.invoke` 按 priority 降序调用绑定的 provider 方法。hook 返回：

```json
{
  "cancel": true
}
```

可以停止后续 hook；返回：

```json
{
  "replace": {"new": "payload"}
}
```

可以替换后续 hook 收到的 payload。

Hook 是服务总线上的扩展点机制，不是 JVM 方法 hook。

## Provider health

```sh
chiribana-api providers.health
chiribana-api providers.health <capability>
```

返回每个 provider 的：

```text
available
transport
entry
classpath
class
binderService
priority
version
methods
```
