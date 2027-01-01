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

[公共管理 SDK 返回类型](RESPONSES.md)介绍两套 SDK 的类型化入口、错误解析和局部失败处理。CLI 返回结构沿用 API v1。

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
  "version": "v0.2.1",
  "versionCode": 3,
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
chiribana-api capability.resolve <capability> [method]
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

没有 provider 时 `selected` 为 `null`；可用候选最高优先级相同时返回 `ambiguous_provider`。provider 的 `version` 和 `description` 会出现在 `providers` 与 `selected` 字段中。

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
<module>:storage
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

调用模块的 `logs.read` / `logs.clear` provider。独立的 storage.info/get/put/remove、logs.append/query/export/tail/search 和 backup.create/verify/preview/apply 见[存储、日志与设置备份](DATA.md)。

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

## 管理组件

[服务、配置、任务与事件](CENTERS.md) 提供清单示例、命令、状态转换、重试与故障恢复说明。

## 事件命令

```sh
chiribana-api events.emit <module> <event> [json-payload]
chiribana-api events.poll <module> [args...]
chiribana-api events.queue [since] [event|*] [pending|delivered|confirmed|dead]
chiribana-api events.dispatch [event]
chiribana-api events.dispatchAsync [event]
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
CHIRIBANA_STATE_DIR     状态目录，默认 /data/adb/chiribana
CHIRIBANA_EVENTS_FILE   事件存储文件
CHIRIBANA_CALLER        capability.call 的调用模块 ID
```

## 权限

以下命令要求 root：

```text
modules.list / modules.get
groups.list / groups.get
config.*
services.*
dashboard.*
permissions.audit / permissions.check
versions.resolve / dependencies.graph
contracts.list / contracts.check / governance.report
metrics.*
scheduler.*
providers.*
zygisk.*
hooks.*
diagnostics.summary
tasks.*
menu.get
apps.*
status.get
storage.*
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
capabilities.list（内置域）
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

## 路由与批量查询

`capabilities.list common` 列出通用契约。内置定义从 spec 下的 capabilities.*.json 和 groups/*.json 编译生成，spec/default-domain 保留 v1 无参数默认域。自定义目录的 authority 与方法需要与提供该目录的模块一致，同域目录重复时返回 ambiguous_catalog。

`capability.resolve <capability> [method]` 与 `capability.call` 按方法筛选，再按可用性和优先级路由。未声明 methods 的旧 provider 仍接受任意方法。provider 可设置 `moduleOnly: true`，只参与明确指定模块的调用，不能满足全局 requires。`providers.health` 保留这些候选，available 仅表示入口可用。目录内的 entry、classpath、capabilityCatalog 需为相对路径，解析链接后也必须留在模块内。

```json
{
  "provides": {
    "status": {
      "entry": "bin/chiribana-provider",
      "methods": ["get"],
      "queries": ["get"],
      "moduleOnly": true
    }
  }
}
```

```sh
chiribana-api status.get example_module
chiribana-api providers.query '[{"module":"example_module","capability":"status","method":"get"}]'
```

批量入口需要 root。请求是 1 到 16 项的 JSON 数组，只接受 module、capability、method。API 先检查全部模块和 queries 声明，任何未授权项都会拒绝整批。各方法必须显式列在 methods 中且接受零参数。随后按输入顺序逐个调用，results 中每项有独立的 ok、data 或 error。超时按各 provider 分别计算。queries 是模块作者对查询语义的承诺，进程自身仍有写入能力。禁止把写操作登记为查询。

公共方法约定如下。

| 方法 | 语义 |
| --- | --- |
| status.get | 返回模块状态对象，字段由实现定义，不含密钥材料 |
| metrics.get | 返回含 stats 对象的统计结果 |
| service.reload | 显式请求重新加载服务，允许产生服务事件 |
| backup.restore | 由指定模块验证并恢复其自己的备份格式 |

Rust SDK 的 `call_api_data(caller, capability, method, args)` 验证 API v1、ok、调用回执和目标方法后只取一次内层 data。CLI 返回结构保持不变。调用者 ID 由环境传递，只适合作为受信模块之间的声明检查，无法隔离具有 root 权限的进程。

## 注册与事件一致性

modules.list 增加 installedCount 和目录、作者、描述、启用、待更新及 WebUI 标记。目录带 disable 或 remove、ID 重复、依赖链失效的模块不参与路由。解析失败的记录仍可供诊断。

事件文件采用旁路锁和同目录临时文件原子替换。单次 provider 返回的事件先整批校验再保存。幂等键限 128 字节，每批最多 64 条。派发时释放写锁，按序号将结果合并回最新队列。并发 dispatch、ack 或 retry 遇到进行中的派发会收到 event_dispatch_busy。队列最多保留 256 条，只淘汰已确认记录。没有可淘汰项时写入返回 event_queue_full。

Zygisk 命令和字段见 [Zygisk 说明](ZYGISK.md)。

服务依赖使用 services.plan，统一诊断使用 diagnostics.summary，带旧值冲突检测的编辑使用 config.snapshot 和 config.commit。参数、示例及 SDK 方法见[管理组件](CENTERS.md)。

## 聚合读取、性能与计划

[调用统计和诊断计划](PERFORMANCE.md)说明 dashboard.snapshot、dashboard.runtime、metrics.* 与 scheduler.* 的调用约定、保留范围和调度条件。以上命令均要求 root。读取模块自定义的能力目录也需要 root。

## 模块治理

[公共管理命令注册](COMMANDS.md)说明如何使用 commands.list 查询当前注册表，含参数类型、默认值和两套 SDK 的公开名称。

[治理约定](GOVERNANCE.md)包含权限边界、版本范围、必需依赖环处理、方法参数及返回值校验。CHIRIBANA_CALLER 无法认证 root 进程身份。[命令速查](GOVERNANCE-REFERENCE.md)列出对应的 Rust 和 Kotlin SDK 方法。
