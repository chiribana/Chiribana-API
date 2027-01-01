# Zygisk v4 与协作声明

Chiribana API v1 和 Zygisk 模块 ABI 是两套独立的版本。CLI、注册表、配置与事件不依赖 Zygisk。安装包按架构附带一个很小的原生观察组件，需要用户已有的 Zygisk 加载器。源码和原始许可见 `zygisk-sdk/zygisk.hpp`。

## 生命周期证据

- `zygisk.status` 返回观察组件 ABI、安装目录下存在的库架构及 `preServerSpecialize`。仅当当前内核启动标识与模块目录内 `.zygisk-server-boot` 相同时，返回 `observed_this_boot`。无证据时返回 `unknown`。没有读取权限、SELinux 拒绝写入、模块热更新及加载器缺失都可能导致未知。标记仅供诊断，不可用作身份或安全证明。
- 观察组件在 `preServerSpecialize` 中尝试写入 36 字节启动标识，权限 0600。它不读取应用参数、不修改特化参数、不安装 Hook、不启动进程、不连接外部服务。应用路径仅请求特化后卸载观察库。
- `zygisk.list` 列出有 Chiribana 清单且声明了 Zygisk 或存在标准 ABI 库的模块。只识别文件存在性。没有清单的模块、非标准加载器和运行时才建立的 Hook 不在覆盖范围。
- `zygisk.plan [target]` 只检查注册表中有效的声明。相同 process 和 target 归成一组，priority 降序、模块 ID 升序。同一目标存在相同优先级，或多人参与且任一方要求独占，计为一个冲突组。排序仅用于诊断，不修改加载器顺序。所有命令需要 root。

## 注册示例

在模块的 `chiribana.json` 中加入以下字段。已有加载器继续管理本模块生命周期。无法确认 ABI 的包装层可省略 apiVersion。

```json
{
  "zygisk": {
    "apiVersion": 4,
    "claims": [
      {"process":"app","target":"sample.resource","priority":20,"exclusive":false}
    ]
  }
}
```

process 仅接受 app 和 system_server。target 为 1 到 256 个非空白可打印 ASCII 字符，按原字符串比较。使用方需要约定同一资源的名称和粒度。每个模块可声明 1 到 128 项，process 与 target 的组合不能重复。普通 `hooks.invoke` 仍然只处理显式的服务扩展点。

## 验证

使用稳定版 Rust 1.89 或更新版本，配置 Android NDK r27c 和两个目标的 API 26 linker。详见 `.github/workflows/build.yml`。

```sh
cargo test --workspace
node scripts/webui-smoke.mjs
cargo build --release -p chiribana-cli --target aarch64-linux-android --target x86_64-linux-android
python scripts/package.py
```

打包脚本从 ANDROID_NDK_HOME 或 ANDROID_NDK_ROOT 找到 Clang，检查 ELF 架构、动态导出符号、路径分隔符和 CLI 执行位。使用模块前应在可恢复的测试设备分别验证不加载 Zygisk 时的 CLI、启用后冷启动、普通应用启动与系统服务稳定性。
