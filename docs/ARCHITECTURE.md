# Chiribana API 架构

> API 协议版本：1  
> 模块版本见 [module.prop](../module.prop)，与协议号和管理 SDK 版本分别维护。

Chiribana API 是 KernelSU 模块的通用能力与事件 API。它解决的是模块之间重复实现公共能力的问题：模块声明自己提供的能力，API 负责发现、解析、路由和记录，客户端只读取 API 的公共结果。

## 1. 边界

Chiribana API 核心只包含通用机制：

```text
模块发现
manifest 解析
group / capability 解析
provider 路由
事件记录与分发
公共配置、菜单、应用、日志、备份、更新查询
```

具体模块的业务逻辑属于模块自身：

```text
接入模块的隐藏规则
接入模块的 KeyMint / Keybox / Keystore 操作
接入模块的 remote provisioning 操作
接入模块的 FUSE / MediaProvider 存储隐藏
```

API 不包含模块专属 provider，也不根据模块 ID 写业务分支。模块通过 capability 暴露能力，通过 event 通知变化。

## 2. 分层

```text
客户端
  WebUI / 原生客户端 / 命令行
       │
       ▼
Chiribana API 核心
  发现与注册
  manifest / group / capability
  provider 调用与权限检查
  事件存储与分发
  公共组件查询
       │
       ▼
接入模块
  module.prop
  chiribana.json
  provider entry
```

核心组件是独立 crate：

```text
crates/core       发现、注册、manifest、group、capability、provider、事件队列
crates/config     settings schema、读取、写入
crates/menu       group 页面与公共页面生成
crates/apps       应用列表与应用详情
crates/logs       日志读取与清理
crates/backup     备份与恢复
crates/update     更新检查
crates/events     模块事件轮询
crates/cli        chiribana-api 命令入口
```

## 3. 模块发现

API 扫描：

```text
/data/adb/modules/<module_dir>/
```

只有存在以下任一文件的目录才会进入模块注册：

```text
chiribana.json
bin/chiribana.json
```

模块的展示字段优先来自 `chiribana.json`，缺失时回退到 `module.prop`：

```text
name
version
versionCode
```

注册记录包含：

```text
id
name
version
versionCode
groups
requires
optionalRequires
provides
valid
errors
warnings
effectiveCapabilities
optionalCapabilities
```

### 状态规则

- `requires` 中声明的 capability 没有任何模块提供时，记录加入 `dependency_missing` 错误，模块变为无效。
- `optionalRequires` 缺失只产生 warning。
- 未知 group 产生 warning，不阻止模块注册。
- manifest 的 `id` 与安装目录名不同会产生 warning。
- manifest 解析失败时仍然生成无效模块记录，并保留错误信息。

## 4. Manifest

模块 manifest 位于：

```text
<module_dir>/chiribana.json
```

或：

```text
<module_dir>/bin/chiribana.json
```

示例：

```json
{
  "api": 1,
  "id": "example_module",
  "name": "Example Module",
  "groups": ["chiribana:group.hide"],
  "requires": [],
  "optionalRequires": [],
  "provides": {
    "status": {
      "entry": "bin/chiribana-provider",
      "methods": ["get"],
      "priority": 10
    }
  },
  "events": {
    "emits": ["example_module:status.changed"],
    "listens": []
  }
}
```

主要字段：

```text
api               必填，当前必须为 1
id                必填，模块命名空间
name              可选
version           可选
versionCode       可选
groups            可选，group 数组
requires          可选，硬 capability 依赖
optionalRequires  可选，软 capability 依赖
provides          capability -> provider 描述
events            emits / listens
```

`id` 是模块身份的一部分。安装目录名、`module.prop` 的 id 和 manifest 的 id 应保持一致；不一致时 API 会报告 warning。

## 5. Group 与 Capability

### 5.1 Group

Group 是一组能力的工具集，同时用于客户端分类。内置 group 包括：

```text
chiribana:group.tee
  TEE keybox、identity、keystore、remote provisioning、kernel

chiribana:group.hide
  隐藏相关应用、scope、设置、状态、日志

chiribana:group.storage
  存储隐藏相关设置、应用、运行时、探测、日志、更新、备份
```

Group 本身不绑定 provider，也不决定业务仲裁。模块加入 group 后获得该 group 的 capability 许可，但调用时仍需要实际 provider 可用。

### 5.2 有效能力

模块的有效能力为：

```text
effectiveCapabilities =
  requires
  ∪ group.capabilities
```

结果排序并去重。`optionalRequires` 单独保存在 `optionalCapabilities`。

### 5.3 调用权限

`capability.call` 支持通过环境变量 `CHIRIBANA_CALLER` 指定调用模块。指定后，API 检查该模块是否拥有此 capability；不满足时返回 `capability_denied`。

模块级 `provider.call <module> <capability> <method>` 直接定位指定模块的 provider，不参与全局 provider 选择。

## 6. Provider 协议

Provider 入口默认是：

```text
<module_dir>/bin/chiribana-provider
```

调用形式：

```sh
chiribana-provider <capability> <method> [args...]
```

成功响应：

```json
{
  "apiVersion": 1,
  "ok": true,
  "data": {}
}
```

失败响应：

```json
{
  "apiVersion": 1,
  "ok": false,
  "error": {
    "code": "invalid_value",
    "message": "expected boolean"
  }
}
```

核心会检查：

```text
provider 文件存在且可执行（不可执行时尝试 sh）
apiVersion 必须为 1
ok 必须是布尔值
方法必须出现在 manifest 的 methods 中
单次 stdout 最大 256 KiB
默认超时 5 秒
provider 的 timeoutMs 可覆盖，范围 1000..60000 毫秒
```

Provider 选择规则：

```text
priority 高的 provider 优先
优先级冲突返回 ambiguous
没有 provider 返回 capability_unavailable
Group 不参与 provider 选择
```

## 7. 事件

模块可以在 manifest 中声明：

```json
{
  "events": {
    "emits": ["module:event.name"],
    "listens": ["other:event.name"]
  }
}
```

事件记录保存在：

```text
/data/adb/chiribana/events.json
```

provider 也可以在成功响应中返回 `events`，API Core 校验来源模块的 `events.emits` 后写入同一个事件队列。事件项可带 `idempotencyKey`，同一模块、同一事件、同一 key 不会重复入队。

可用环境变量 `CHIRIBANA_EVENTS_FILE` 覆盖。事件队列最多保留 256 条记录。

APIs：

```text
events.emit <module> <event> [json-payload]
events.poll <module> [args...]
events.queue [since-sequence]
events.dispatch
```

- `events.emit` 只允许发送 manifest 声明的 event。
- `events.queue` 返回指定序号之后的事件记录。
- `events.dispatch` 将未投递事件发送给声明 listens 的模块，调用其 `events` capability 的 `accept` 方法。
- 模块没有监听者或所有监听者成功时，事件标记为已投递。

## 8. API 命令

API 二进制：

```text
/data/adb/modules/chiribana_api/bin/chiribana-api
```

命令分为核心命令、公共组件命令和调试命令：

```text
system.info
modules.list
modules.get <module>
groups.list
groups.get <group>
capabilities.list

config.schema <module>
config.values <module>
config.set <module> <key> <value>
config.apply <module>
config.applied <module>
config.restoreDefaults <module>

menu.get <group> [page]

apps.list <module>
apps.detail <module> <package>
status.get <module>
logs.read <module> [args...]
logs.clear <module>
backup.export <module> [args...]
backup.restore <module> [args...]
update.check <module>

events.poll <module> [args...]
events.emit <module> <event> [json-payload]
events.queue [since]
events.dispatch

provider.call <module> <capability> <method> [args...]
capability.resolve <capability>
capability.call <capability> <method> [args...]

debug.group <group>
```

完整参数和返回字段见 [API.md](API.md)。

## 9. 环境变量

```text
CHIRIBANA_API_DIR       API 模块目录，默认根据可执行文件推断
CHIRIBANA_MODULES_DIR   KernelSU 模块目录，默认 /data/adb/modules
CHIRIBANA_EVENTS_FILE   事件存储路径，默认 /data/adb/chiribana/events.json
CHIRIBANA_CALLER        调用方模块 ID，用于 capability.call 权限检查
```

## 10. 安全与错误模型

API 对需要读取模块目录或调用 provider 的命令要求 root。没有权限时返回：

```json
{
  "apiVersion": 1,
  "ok": false,
  "error": {
    "code": "permission_denied",
    "message": "root is required"
  }
}
```

常见错误码：

```text
permission_denied
invalid_arguments
module_not_found
module_invalid
group_not_found
capability_unavailable
capability_denied
method_not_allowed
provider_not_found
provider_failed
provider_timeout
provider_output_too_large
invalid_provider_response
event_not_declared
event_store_error
invalid_payload
```

API 的职责是返回明确的协议错误，不替模块解释业务状态。模块自己的 provider 负责业务级校验。

## 11. 客户端

WebUI 是公共展示层：

```text
首页读取 modules.list，关于页读取 system.info
按声明查询 status.get，手动检查更新时查询 update.check
显示模块列表与模块详情
显示 group、capability、提供接口、状态和警告
不渲染第三方模块的业务页面
```

模块业务操作由模块自己的客户端或 provider capability 完成。WebUI 只负责发起通用查询和展示结果。

WebUI 的布局与接口约定见 [WEBUI.md](WEBUI.md)。

## 12. 模块命名空间

模块 ID、capability 和 event 由模块 manifest 自行声明。API 不维护固定模块名单，也不包含特定模块的业务逻辑。


## Extension points and event acknowledgement

`hooks` manifest 绑定为模块间扩展点；`hooks.invoke` 按 priority 调用 provider 方法，支持 `cancel` 和 `replace`。

事件记录增加 `attempts` 和 `confirmed`。`events.dispatch` 投递失败时保留未投递状态；`events.ack` 确认，`events.retry` 复位未确认事件。
