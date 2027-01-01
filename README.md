# Chiribana API

Chiribana API 是面向 KernelSU 模块的通用能力与事件框架。API 核心负责模块发现、manifest 解析、group/capability 解析、provider 调用、事件记录与公共查询；模块通过自己的 manifest 和 provider 接入，不把模块业务逻辑放进 API 核心。

- 模块 ID：`chiribana_api`
- 模块版本：`v0.1`
- 协议版本：`apiVersion = 1`
- 语言：Rust
- 构建：GitHub Actions
- 测试：Android 设备 / 模拟器

## 功能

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
- [模块适配记录](docs/ADAPTATION.md)
- [WebUI](docs/WEBUI.md)

## 规范

- [模块 manifest Schema](spec/manifest.schema.json)
- [Group Schema](spec/group.schema.json)
- [Provider 协议](spec/provider-protocol.md)
- [TEE 能力目录](spec/capabilities.tee.json)
- [HMA 能力目录](spec/capabilities.hma.json)
- [TEE Group](spec/groups/tee.json)
- [隐藏 Group](spec/groups/hide.json)
- [存储 Group](spec/groups/storage.json)

## 模块命名空间

```text
chiribana:group.tee
chiribana:group.hide
chiribana:group.storage
oh_my_keymint
rkp_mfr_auto
hma_oss_zygisk
tosya
zygisk_fusehide
```

API 核心不定义具体模块的业务逻辑；模块通过自己的 manifest 和 provider 提供能力。
