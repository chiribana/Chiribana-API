# Chiribana API v0.2.1 更新说明

本版模块版本号为 3。管理协议仍为 v1，Rust 与 Kotlin 管理 SDK 源码包版本仍为 1.0.0。继续使用外置 Zygisk。

本版修复了部分查询、写入和任务恢复会接受异常编号的问题。事件、任务和本地日志在读取时统一校验编号。损坏的文件会保留原样，详见[历史文件检查](CENTERS.md#持久化和验证)。新增事件载荷最多嵌套 120 层，过深的任务或监听器结果只保存省略原因。已损坏的旧文件不会自动修复。

自 v0.2 起两个架构分别使用独立更新地址，并提供安装前检查、发行清单和离线归档校验。

## 如何从 v0.1 迁移

旧版两个架构都请求同一个 `main/update.json`。这个静态文件无法识别设备，保留原始 v0.1 记录且不再提高版本号。旧记录里的下载地址只适用于 ARM64。不要从旧记录为 x86_64 下载包。

首次迁移请从同一次正式发行中手动选择一个 ZIP，核对校验值后用模块管理器安装。可用 `adb shell getprop ro.product.cpu.abi` 查询主 ABI。模拟器的 ARM 应用转译能力不能用来选择系统模块。

| 主 ABI | 安装文件 | 新版检查的更新文件 |
| --- | --- | --- |
| arm64-v8a | Chiribana-API-arm64.zip | update-arm64.json |
| x86_64 | Chiribana-API-x86_64.zip | update-x86_64.json |

管理器需要支持 GitHub Releases 的 HTTPS 跳转。新版 ZIP 的 `module.prop` 指向本仓库 `releases/latest/download/` 下对应的更新文件，文件中的 ZIP 链接固定到具体版本标签。只有包含全部文件的正式发行被设为 Latest 后，更新地址才可用。预发布包或本地打包不会切换在线版本。

安装脚本优先读取系统主 ABI，缺失时使用管理器的 ARCH。已知的两种来源发生冲突、架构不支持或无法确认时终止。首次安装也会检查包内模块 ID、协议号和版本号。已有模块须使用相同 ID 和协议号，且版本号可读。允许同版本修复安装，拒绝覆盖更高版本。检查在脚本设置权限前执行，管理器负责暂存和失败清理。旧包的安装器不具备这些防护。

## 发布人员操作

| 版本 | 来源 | 维护规则 |
| --- | --- | --- |
| 模块 | 根目录 module.prop | 每次正式发行使用新标签和严格递增的 versionCode。源文件不设置共享 updateJson |
| API 协议 | APIVERSION | 校验与 Rust API_VERSION 一致。协议迁移需另行设计 |
| 管理 SDK | crates/native-sdk/Cargo.toml 的 package.version | 独立维护，适用于同一源码归档中的两套绑定 |

工作区 Cargo 版本用于内部 crate。修改模块版号无需修改协议、SDK 或工作区版本。更新本页顶部的发行说明后，按[构建说明](ZYGISK.md#验证)构建两个目标，打包和复核需要 Python 3.11+。安装脚本测试需要 POSIX sh，Windows 可设置 TEST_SH 指向 Git Bash。

```sh
python scripts/package.py
python scripts/release.py dist
python scripts/release_licenses.py --archives dist
python scripts/test-release.py --previous ../previous-release
python scripts/release.py dist --previous ../previous-release --archive ../release-v0.2.1
```

用已核实的上一正式发行目录替换示例路径。离线测试未传入历史目录时跳过历史恢复演练。旧版目录需含原始三个 ZIP 及 SHA256SUMS.txt。归档命令先校验两套发行文件、比较模块版号，再写入新目录。已有目录不会被覆盖。CI 只构建候选文件，正式发布前还需要与上一正式发行对照。

将三个 ZIP、两个 update JSON、release.json 和 SHA256SUMS.txt 作为同一次发行的七个独立附件。标签应与模块 version 完全一致，标签所指源码必须含本页。发布前检查附件与本地归档一致，保留上一版的完整文件。不要把缺少任一架构附件的发行设为 Latest。

`release.json` 记录三个版本、每个 ABI 对应的文件和更新地址以及三个 ZIP 的 SHA-256。校验表覆盖三个 ZIP 和三个 JSON，避免自引用。摘要用于检测内容变化，无法单独证明发行者身份。请从可信渠道取得校验表。离线检查不会访问 GitHub，也不能验证管理器的联网行为。

## 回退范围

发布异常时可将 Latest 指向上一套具有双架构更新文件的完好发行，阻止继续提供问题版本。v0.1 缺少这两份文件。已安装的高版本不会自动降级。需要向已升级用户分发修复时，基于确认兼容的代码使用更高版本号重新发行。

历史恢复测试在临时目录依次写入旧版、候选版、旧版的模块属性、协议号、安装脚本、CLI 和架构库，比较恢复前后的哈希。它不会安装模块、迁移用户数据或验证设备重启后的状态。
