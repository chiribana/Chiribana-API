# Provider 调用协议 v1

Provider 是模块对某个 capability 的实现。

## 入口

模块在 manifest 中声明：

```json
{
  "provides": {
    "tee.keybox": {
      "entry": "bin/chiribana-provider",
      "methods": ["read", "validate", "replace"],
      "priority": 100
    }
  }
}
```

`entry` 相对于模块目录。省略时使用：

```text
bin/chiribana-provider
```

Provider 还可以声明 `version` 和 `description`，用于 service discovery；`priority` 用于多 provider 选择。

原生 Android provider 可以声明：

```json
{
  "transport": "app_process",
  "classpath": "manager.apk",
  "class": "org.example.Provider",
  "binderService": "example_service"
}
```

API Core 会直接执行 `app_process /system/bin <class> <capability> <method> [args...]`，并把 `CLASSPATH` 指向模块目录内的 classpath 文件。声明 `binderService` 时还会设置 `CHIRIBANA_PROVIDER_SERVICE` 环境变量，provider 可用它发现自身需要绑定的 Android service。默认的 `exec` transport 仍然使用 `entry`。

## 调用

API 核心解析 capability 后调用：

```sh
<module>/bin/chiribana-provider <capability> <method> [args...]
```

示例：

```sh
example_module/bin/chiribana-provider tee.keybox read
example_module/bin/chiribana-provider tee.keybox validate
example_module/bin/chiribana-provider tee.rkp status
```

Provider 不得要求调用方知道 provider 的具体模块名。

## 返回

成功：

```json
{
  "apiVersion": 1,
  "ok": true,
  "data": {}
}
```

provider 可以在成功响应中附带可选的 `events` 数组。API Core 会在 provider 调用成功后校验事件是否在模块 manifest 的 `events.emits` 中声明，并写入事件队列：

```json
{
  "apiVersion": 1,
  "ok": true,
  "data": {
    "generation": 42
  },
  "events": [
    {
      "event": "example_module:config.changed",
      "payload": {
        "generation": 42
      },
      "idempotencyKey": "example-config-42"
    }
  ]
}
```

限制：

```text
events 必须是数组
单次响应最多 64 条事件
event 必须在模块 manifest.events.emits 中声明
payload 必须是合法 JSON
idempotencyKey 可选，最多 128 个字符
同一模块、同一事件、同一 idempotencyKey 重复出现时不重复入队
事件写入失败时调用返回错误
```

失败：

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

## 约束

```text
apiVersion 必须为 1
所有输出为 JSON
单次调用超时 5 秒
stdout 最大 256 KiB
stderr 不进入协议响应
root 权限由调用方和模块共同确认
```

## Capability 方法

一个 capability 可以有多个方法，但必须在 manifest 中声明：

```json
{
  "provides": {
    "tee.keybox": {
      "methods": ["read", "validate", "replace"]
    }
  }
}
```

API 核心在调用前校验 method 是否在声明中。

## Provider 选择

一个 capability 可以有多个 provider：

```json
{
  "provides": {
    "tee.keybox": {
      "priority": 100
    }
  }
}
```

规则：

```text
priority 高的优先
同优先级标记为 ambiguous
没有可用 provider 返回 capability_unavailable
```

Group 不参与 provider 选择。

## 错误码

常见错误：

```text
invalid_arguments
invalid_value
not_supported
capability_unavailable
provider_not_found
provider_timeout
provider_failed
invalid_provider_response
permission_denied
```

## 命名空间

Provider 的归属由模块 ID 决定：

```text
example_module:example.capability
example_module:example.capability
example_module:example.capability
example_module:example.capability
```

调用方使用 capability：

```text
tee.keybox
tee.identity
tee.rkp
tee.kernel
```

不能直接依赖：

```text
example_module
example_module
```


## Provider context

API Core 调用任何 provider 时都会注入：

```text
CHIRIBANA_MODULE_ID
CHIRIBANA_MODULE_DIR
CHIRIBANA_CAPABILITY
CHIRIBANA_METHOD
CHIRIBANA_API_BINARY
CHIRIBANA_PROVIDER_SERVICE（声明了 binderService 时）
```

模块应该优先使用这些值，而不是硬编码模块目录、模块 ID 或 API 二进制路径。

## 可选路由字段

- `moduleOnly` 默认 false。为 true 时仅接受明确指定模块的调用。
- `queries` 默认空数组。只将 methods 中无参数、可安全查询的方法列入其中。
- `zygisk` 位于 manifest 顶层，详见 [Zygisk 声明](../docs/ZYGISK.md)。

## 可选管理能力

服务探测方法通过 queries 声明，健康结论使用 data.healthy 布尔值。零参数后台任务可在 tasks 中显式声明，使用 CHIRIBANA_TASK_ID 上报进度。settings.transactionKeys 仅用于可安全保存并恢复的配置。events.filters 按载荷顶层字段匹配。约束与状态转换见[管理组件](../docs/CENTERS.md)。

## 日志和备份

logs.read 可返回含 value、size、lines、truncated 的对象。公共 SDK 的 text_log 和 textLog 统一截取日志尾部。专用 app_process 入口可调用 Kotlin 的 finishProvider 结束一次性响应。公共设置备份只使用可回滚字段，原有 backup.export、backup.restore 仍由 provider 解释。详见[存储、日志与设置备份](../docs/DATA.md)。
