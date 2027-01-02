# 模块接入指南

本文说明 KernelSU 模块如何接入 Chiribana API。API 只提供通用机制，模块自己保存业务数据、实现 provider，并通过 manifest 声明能力。

## 1. 目录结构

模块安装目录：

```text
/data/adb/modules/<module_dir>/
├── module.prop
├── chiribana.json
└── bin/
    └── chiribana-provider
```

可选文件：

```text
bin/chiribana.json      manifest 的另一种位置
webroot/                模块自己的 WebUI（可选）
```

`chiribana.json` 的 `id` 应与 `<module_dir>` 和 `module.prop` 的 `id` 一致。目录名不一致会产生 warning，但模块仍可能被加载。

## 2. module.prop

示例：

```properties
id=example_module
name=Example Module
version=1.0.0
versionCode=1
author=Example Author
description=Example module for Chiribana API
```

`name`、`version`、`versionCode` 是 manifest 字段缺失时的回退值。建议保持 `id` 一致。

## 3. chiribana.json

最小示例：

```json
{
  "api": 1,
  "id": "example_module",
  "name": "Example Module",
  "version": "1.0.0",
  "versionCode": 1,
  "groups": ["chiribana:group.hide"],
  "requires": [],
  "optionalRequires": [],
  "provides": {
    "status": {
      "entry": "bin/chiribana-provider",
      "methods": ["get"],
      "priority": 0,
      "version": "1.0.0"
    }
  },
  "events": {
    "emits": ["example_module:status.changed"],
    "listens": []
  }
}
```

字段：

```text
api               必填，当前只能为 1
id                必填，模块命名空间
name              可选，显示名称
version           可选，显示版本
versionCode       可选，整数版本代码
groups            可选，group 列表
requires          可选，硬依赖 capability
optionalRequires  可选，软依赖 capability
conflicts         可选，冲突 capability 或 module id
provides          capability -> provider
events            emits / listens
```

Schema：

```text
spec/manifest.schema.json
```

## 4. Group

内置 group：

```text
chiribana:group.tee
chiribana:group.hide
chiribana:group.storage
```

加入 group：

```json
{
  "groups": ["chiribana:group.storage"]
}
```

加入 group 会自动把 group 的 capability 加入 `effectiveCapabilities`，但不会强制要求对应 provider 已安装。

未知 group 会产生 warning，不会产生硬错误。

## 5. Capability 与依赖

模块可以只声明 `requires`：

```json
{
  "id": "example_module",
  "requires": ["tee.keybox"]
}
```

语义：

```text
requires          硬依赖，缺失时模块 valid=false
optionalRequires  软依赖，缺失时只产生 warning
groups            可选，加入后获得 group capability 集合
```

有效能力：

```text
effectiveCapabilities = requires + group.capabilities
```

## 6. Provider

### 6.1 方法

Provider 入口：

```sh
bin/chiribana-provider <capability> <method> [args...]
```

manifest 必须声明方法和入口：

```json
{
  "provides": {
    "settings": {
      "entry": "bin/chiribana-provider",
      "methods": ["values", "set"],
      "priority": 0
    }
  }
}
```

### 6.2 返回协议

成功：

```json
{
  "apiVersion": 1,
  "ok": true,
  "data": {
    "result": "ok"
  }
}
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

约束：

```text
apiVersion 必须为 1
所有输出必须是 JSON
stdout 最大 256 KiB
默认超时 5 秒
超时由 provider 的 timeoutMs 覆盖，范围 1000..60000 ms
stderr 不进入协议响应
成功响应可选 events 数组，事件必须已在 events.emits 中声明；事件可用 idempotencyKey 去重
```

### 6.3 优先级

同一个 capability 有多个 provider 时，按 `priority` 选择；相同最高优先级会返回 `ambiguous`。没有 provider 返回 `capability_unavailable`。

`provider.call` 可以跳过全局选择，直接调用指定模块的 provider；`capability.call` 则按 capability 路由。

### 6.4 权限

`capability.call` 可以通过环境变量指定调用模块：

```sh
CHIRIBANA_CALLER=example_module \
  chiribana-api capability.call tee.keybox read
```

API 会检查调用模块是否拥有该 capability。

## 7. Events

声明：

```json
{
  "events": {
    "emits": ["example_module:status.changed"],
    "listens": ["example_module:example.event"]
  }
}
```

发送：

```sh
chiribana-api events.emit example_module example_module:status.changed '{"ok":true}'
```

事件存储：

```text
/data/adb/chiribana/events.json
```

监听模块需要提供 `events` capability 的 `accept` 方法。API 分发给声明 `listens` 的模块。

## 8. 推荐接入顺序

```text
1. 确定模块 id 与安装目录一致
2. 写 module.prop
3. 写 chiribana.json
4. 实现 bin/chiribana-provider
5. 用 modules.list 检查模块是否被发现
6. 用 modules.get 检查 manifest / warnings
7. 用 provider.call 直接验证模块
8. 用 capability.resolve 检查路由
9. 在 WebUI 详情页检查展示
```

## 9. 命令自检示例

```sh
API=/data/adb/modules/chiribana_api/bin/chiribana-api

$API modules.list
$API modules.get example_module
$API provider.call example_module status get
$API capability.resolve status
```

## 10. 常见问题

### 模块显示 API 版本无效

WebUI 读取 `modules.list` 返回的 `apiVersion`。请检查模块清单的 `api` 是否为 1，查看记录中的 `errors` 了解解析失败原因。

### 模块 id 与目录不一致

API 会报告：

```text
manifest id <id> does not match directory <dir>
```

修正 `chiribana.json` 的 `id`，或使用一致的安装目录。

### 作者、描述为空

WebUI 使用 `modules.list` 返回的 `author` 和 `description`。请检查模块安装目录下 `module.prop` 中的同名字段，然后刷新模块列表。

### provider 返回无法解析的数据

确认 provider 的 stdout 只有单个 JSON 对象，并且包含 `apiVersion` 与布尔值 `ok`。provider 的 stderr 不会作为协议响应。
