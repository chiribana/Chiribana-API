# Chiribana API

Chiribana API 是面向 KernelSU 模块的通用能力与事件框架。API 核心负责模块发现、manifest 解析、group/capability 解析、provider 调用、事件记录与公共查询；模块通过自己的 manifest 和 provider 接入，不把模块业务逻辑放进 API 核心。

- 模块 ID：`chiribana_api`
- 模块版本见 [module.prop](module.prop)
- [双架构更新、升级与历史归档](docs/RELEASES.md)
- 协议版本：`apiVersion = 1`
- 语言：Rust、C++、Kotlin
- 构建：GitHub Actions
- 测试：Android 设备 / 模拟器

## 开源协议

Chiribana API v1 的原创代码、SDK、协议规范与文档沿用 [Apache-2.0](LICENSE)。[项目署名](NOTICE)与[第三方声明](THIRD_PARTY_NOTICES.md)随安装包和管理 SDK 源码包提供。第三方文件保留各自的授权，接入 API 的独立模块自行声明许可。

详见[许可范围与发布检查](docs/LICENSING.md)。v1 继续使用外置 Zygisk，内置运行时仅列入 v2 规划。

## 功能

- [类型化请求与日志、事件、任务分页](docs/REQUESTS.md) · [SDK 兼容性检查](docs/COMMANDS.md#sdk-兼容性检查)
- [Rust 与 Kotlin 类型化返回值](docs/RESPONSES.md) · [返回模型与错误码速查](docs/RESPONSES-REFERENCE.md)
- [WebUI 公共管理命令目录](docs/WEBUI.md#公共管理命令目录)，支持按分组、参数和 SDK 名称查阅
- [管理命令注册与参数规则](docs/COMMANDS.md) · [完整注册表速查](docs/COMMANDS-REFERENCE.md)

- [跨模块结构化日志搜索](docs/DATA.md#跨模块搜索)
- [接口版本对比与兼容性检查](docs/GOVERNANCE.md#接口版本对比)
- [可选参数、嵌套对象与仅返回值校验](docs/GOVERNANCE.md#可选参数与嵌套对象)
- [权限范围、接口版本、依赖与契约](docs/GOVERNANCE.md)

- [聚合读取、调用统计与诊断计划](docs/PERFORMANCE.md)

- [Zygisk v4 生命周期诊断与声明冲突检查](docs/ZYGISK.md)
- [方法路由、模块限定能力与批量查询](docs/API.md#路由与批量查询)

- 自动发现提供 `chiribana.json` 的 KernelSU 模块
- 解析 manifest、group、capability、provider 和 events
- 按 capability 路由到模块 provider
- 支持模块级 `provider.call`
- 支持全局 `capability.call` 和 provider 解析
- 事件 `emit`、`queue`、`dispatch` 和模块 `events.poll`
- 公共组件查询：配置、菜单、应用、日志、备份、更新、状态
- WebUI：模块列表、模块详情、关于页
- 跟随系统深色 / 浅色主题的 WebUI

## 快速开始

按设备主 ABI 选择安装包。旧版 v0.1 的两个架构共用更新源，首次迁移需自行选择匹配的 ZIP。ARM64 使用 `Chiribana-API-arm64.zip`，x86_64 使用 `Chiribana-API-x86_64.zip`。

安装模块后，通过 root shell 调用：

```sh
API=/data/adb/modules/chiribana_api/bin/chiribana-api

$API system.info
$API modules.list
$API groups.list
$API capabilities.list
```

仓库内还包含 WebUI。KernelSU 管理器打开 WebUI 后，主页显示：

```text
已安装 N 个模块 · M 个支持 Chiribana API 的模块
```

模块卡片可以进入详情；详情包含版本、作者、模块 ID、接入状态、模块 API 版本、能力、模块状态、更多信息、提供的接口和模块警告。

## 核心设计

```text
Capability   调用契约
Provider     模块实现
Group        能力工具集 / UI 分类
Requires     显式硬依赖
Optional     可选依赖
Events       变更通知
```

模块可以：

- 加入一个或多个 group
- 自动获得 group 中的全部 capability
- 显式声明 `requires` / `optionalRequires`
- 没有 group 时仍然可以被发现
- 只提供 manifest 和 provider，不实现公共 UI 和公共页面

核心负责：

- 模块发现
- manifest 解析
- group 解析
- capability 解析
- provider 调用
- 事件分发
- 设置、菜单、应用、日志、备份、更新等公共查询

## 模块接入

模块目录至少提供：

```text
/data/adb/modules/<module_dir>/
├── module.prop
├── chiribana.json
└── bin/chiribana-provider
```

`chiribana.json` 示例：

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
      "priority": 0
    }
  },
  "events": {
    "emits": ["example_module:status.changed"],
    "listens": []
  }
}
```

`chiribana.json` 的 `id` 应与模块安装目录名和 `module.prop` 的 `id` 保持一致。目录名不同会在 API 模块记录中产生 warning。

## 仓库结构

```text
Chiribana-API/
├── crates/
│   ├── core/       发现、manifest、group、capability、provider、事件
│   ├── cli/        chiribana-api 命令入口
│   ├── config/     配置 schema、读取和写入
│   ├── menu/       公共页面生成
│   ├── apps/       应用查询
│   ├── logs/       日志组件
│   ├── backup/     备份与恢复
│   ├── update/     更新检查
│   └── events/     事件组件
├── spec/           manifest、group、provider 协议和规范
├── docs/           架构、API、模块接入和 WebUI 文档
├── webroot/        KernelSU WebUI
├── module.prop     模块元数据
├── customize.sh    安装脚本
└── .github/        GitHub Actions 构建流程
```

## 文档

- [架构](docs/ARCHITECTURE.md)
- [API 命令与返回格式](docs/API.md)
- [模块接入指南](docs/MODULE-GUIDE.md)
- [WebUI](docs/WEBUI.md)
- [服务、配置、任务与事件](docs/CENTERS.md)
- [存储、日志与设置备份](docs/DATA.md)

## 规范

- [模块 manifest Schema](spec/manifest.schema.json)
- [Group Schema](spec/group.schema.json)
- [Provider 协议](spec/provider-protocol.md)
- [TEE 能力目录](spec/capabilities.tee.json)
- [TEE Group](spec/groups/tee.json)
- [隐藏 Group](spec/groups/hide.json)
- [存储 Group](spec/groups/storage.json)

## 模块命名空间

模块 ID 与 capability 由各模块自己的 manifest 声明。API 不维护第三方模块名单，也不包含特定模块的业务逻辑。
