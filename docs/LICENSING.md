# Chiribana API v1 开源许可与发布检查

v1 沿用工作区和独立 Rust SDK 已声明的 [Apache License 2.0](../LICENSE)。[NOTICE](../NOTICE) 记录项目署名，[第三方清单](../THIRD_PARTY_NOTICES.md) 保留各组件的许可和署名。英文许可原文为准。

## 许可范围

| 内容 | 处理方式 |
| --- | --- |
| 本项目原创的 CLI、管理组件、WebUI、SDK、协议规范、示例、脚本与文档 | Apache-2.0。文件另有声明的，按该声明处理 |
| `zygisk-sdk/zygisk.hpp` | 保留 John “topjohnwu” Wu 的原始许可及署名，原文另收录于第三方清单 |
| Cargo 外部依赖 | 按锁定版本分别列出原始表达式与采用的许可文本。当前可选许可采用 MIT，并保留 Unicode 数据等附加许可 |
| Rust 标准库和 Android NDK | 安装包的 `licenses/` 目录保存构建环境提供的声明。文件覆盖范围可能大于实际链接内容 |
| 独立安装的运行时及接入模块 | 各自保留原授权。项目的许可声明不替这些组件授权 |

再分发原创部分时，按 Apache-2.0 第 4 节保留适用的声明，提供许可副本，并在修改过的文件中显著标注变更。再分发第三方材料时，还需逐项满足相应条款。未确认权属的外来代码或素材不能直接归为原创。

## 发行包

两个 Android 安装包和管理 SDK 源码包的根目录均提供 `LICENSE`、`NOTICE`、`THIRD_PARTY_NOTICES.md`。共用的清单列出整个工作区的锁定依赖，方便追溯。SDK 源码包不捆绑 Cargo 依赖或 Android 二进制，下游需按自身构建结果确认实际分发的依赖。

只有 Android 安装包还包含下列三个文件。

- `licenses/rust/COPYRIGHT-library.html` 来自构建该版本的 Rust 工具链。
- `licenses/android/NOTICE` 和 `licenses/android/NOTICE.toolchain` 来自对应 Android NDK。保留工具链声明不表示安装包分发了编译器，也不改变项目原创部分的授权。

## 维护与复核

在仓库根目录执行下列检查。需要 Python 3.10 或更新版本、Rust 和与 `Cargo.lock` 匹配的本地依赖缓存。首次准备缓存可执行 `cargo fetch --locked`。许可检查本身使用离线模式。

```sh
python scripts/release_licenses.py
python scripts/test-licenses.py
```

更新依赖后，先复核上游许可、文件级例外和新增来源，再执行 `python scripts/release_licenses.py --write`。检查清单差异，将 `Cargo.lock` 与清单一起纳入版本控制。生成器从 Cargo 元数据、包根目录的许可和附加声明、Rust 源码中的行注释署名及标准头文件提取内容。遇到未支持的来源或授权组合时会停止。清单不替代对外来素材、其他语言和实际链接方式的人工复核。

打包程序会检查清单是否与源码一致，并回读每个 ZIP。复核已有归档时，使用与构建时相同的 Rust 和 Android NDK，设置 `ANDROID_NDK_HOME` 或 `ANDROID_NDK_ROOT`，再运行下列命令。可将 `dist` 换为三个 ZIP 所在的目录。

```sh
python scripts/release_licenses.py --archives dist
```

## v2 预留范围

仓库的 `backends/zygisk/` 仅存放规划说明。v1 未引入 NyaZygisk，不发布内置运行时，也不拦截已有外置运行时。若 v2 引入 GPLv3 组件，需要根据最终代码来源和组合方式重新确认授权、修改声明和对应源码的分发范围。
