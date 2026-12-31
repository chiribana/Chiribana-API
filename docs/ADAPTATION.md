# 模块适配记录

本文记录 HMA、CustomMyKeymint、RKP、FuseHide 接入 Chiribana API 的过程和前后对比。

> 数据来自本仓库工作区保留的模块 ZIP 和适配文件，记录时间为 2026-12-31。

## 总览

| 模块 | 适配前 | 适配后 | 主要变化 |
| --- | --- | --- | --- |
| HMA-OSS | 无 API 文件 | manifest + provider，API 负载 14,001 B，当前 ZIP 10,697,560 B | 将应用、隐藏、设置、状态、日志接到统一 API |
| CustomMyKeymint | ZIP 9,552,817 B，无 API 文件 | ZIP 9,514,443 B，API 文件 4 个，共 559,338 B | 增加编译型 provider，接入 TEE group |
| RKP-Mfr-Auto-Match | ZIP 784,124 B，无 API 文件 | ZIP 802,342 B，API 文件 2 个，共 4,792 B | 增加 shell provider，接入 TEE group |
| FuseHide | 1.251 ZIP 9,365,105 B，provider 1,902 B，manifest 1,697 B | 1.255 ZIP 9,365,105 B，provider 4,337 B，manifest 2,081 B | provider 补齐 applied/backup/runtime 等能力并修正目录和作者读取 |

## HMA-OSS

### 适配内容

新增：

```text
chiribana.json
bin/chiribana-provider
```

接入的能力：

```text
apps
hide.scope
logs
settings
status
```

所属 group：

```text
chiribana:group.hide
```

### 前后对比

| 项目 | 适配前 | 适配后 |
| --- | --- | --- |
| API manifest | 无 | 2,170 B |
| API provider | 无 | 11,831 B |
| API 文件总数 | 0 | 2 |
| API 负载 | 0 B | 14,001 B |
| 模块 ZIP | 基线未保留 | 10,697,560 B |

适配过程中的迭代：

```text
初始 provider:  9,778 B
初始 manifest:  2,071 B
最终 provider: 11,831 B
最终 manifest:  2,170 B
```

### 适配经历

- 把应用列表、隐藏 scope、设置读写、服务状态和日志从模块自身页面逻辑中拆出来，交给 provider。
- API 只负责 `modules.list`、`provider.call` 和公共组件查询，不在 API 核心写 HMA 专属页面。
- provider 继续使用 HMA 自己的配置和隐藏判定；API 不复制这些业务规则。
- HMA 的 provider 使用 shell，新增体积较小，主要变化是新增 manifest 和入口脚本，不增加大型二进制。

## CustomMyKeymint

### 适配内容

新增：

```text
chiribana.json
libs/arm64-v8a/chiribana-provider
libs/arm64-v8a/chiribana-provider.sha256
chiribana.json.sha256
```

所属 group：

```text
chiribana:group.tee
```

实际提供：

```text
events
tee.identity
tee.keybox
tee.keystore
tee.rkp.local
tee.rkp.repair
```

### 前后对比

| 项目 | 适配前 ZIP | 适配后 ZIP |
| --- | --- | --- |
| ZIP 大小 | 9,552,817 B | 9,514,443 B |
| 文件数量 | 126 | 132 |
| API manifest | 无 | 994 B |
| API provider | 无 | 558,216 B |
| API checksum 文件 | 无 | 2 × 64 B |
| API 文件总数 | 0 | 4 |
| API 负载 | 0 B | 559,338 B |

ZIP 变化：

```text
9,514,443 - 9,552,817 = -38,374 B
约 -0.4%
```

### 适配经历

- provider 是编译型二进制，因此 API 负载明显大于 shell provider。
- CMK 的 provider 负责 KeyMint、Keybox、Keystore、identity 和本地 RKP 操作；API 只做统一路由，不包含证书签发逻辑。
- 接入时修复了安装包未复制 provider 和 manifest 的问题；最终安装包需要确保 `libs/arm64-v8a/chiribana-provider` 与 `chiribana.json` 都存在。
- TEE 能力使用 group 聚合，没有新增公共 TEE 扩展模块，由 CMK 和 RKP 各自提供自己负责的能力。
- identity 读取使用模块自己的配置格式；API 只读取解析后的结果，不依赖 CMK 配置文件的完整 TOML 语义。

## RKP-Mfr-Auto-Match

### 适配内容

新增：

```text
chiribana.json
bin/chiribana-provider
```

所属 group：

```text
chiribana:group.tee
```

实际提供：

```text
tee.rkp
tee.kernel
tee.identity.reconcile
```

### 前后对比

| 项目 | 适配前 | 适配后 |
| --- | --- | --- |
| ZIP 大小 | 784,124 B | 802,342 B |
| ZIP 文件数 | 43 | 36 |
| API manifest | 无 | 781 B |
| API provider | 无 | 4,011 B |
| API 文件总数 | 0 | 2 |
| API 负载 | 0 B | 4,792 B |

ZIP 变化：

```text
802,342 - 784,124 = +18,218 B
约 +2.3%
```

### 适配经历

- 使用 shell provider，接入成本主要是 manifest、入口脚本和安装脚本复制逻辑。
- 通过 `provider.call` 暴露 RKP 业务操作；API 不写厂商映射、boot state 或 LKM 业务。
- 冲突只在 TEE 能力结果中报告，不在 API 层自动覆盖。
- 安装时曾出现热安装漏复制 provider 的问题，修复 `customize.sh` 后确认 `bin/chiribana-provider` 和 `chiribana.json` 都会进入模块目录。
- ZIP 文件数变化来自构建/安装脚本调整，API 部分本身只有 2 个文件。

## FuseHide

### 适配内容

新增或调整：

```text
chiribana.json
bin/chiribana-provider
```

所属 group：

```text
chiribana:group.storage
```

实际提供：

```text
apps
backup
logs
probe
runtime
settings
update
```

### 前后对比

| 项目 | 1.251 | 1.255 |
| --- | --- | --- |
| ZIP 大小 | 9,365,105 B | 9,365,105 B |
| provider 大小 | 1,902 B | 4,337 B |
| manifest 大小 | 1,697 B | 2,081 B |
| provider 增长 | - | +2,435 B |
| manifest 增长 | - | +384 B |

两版 ZIP 大小相同，但 provider 和 manifest 体积增加，说明压缩包大小受整体压缩和对齐影响，不能只用 ZIP 大小判断适配成本。

### 适配经历

- 接入 storage group，provider 负责 settings、apps、runtime、probe、logs、update、backup。
- settings 采用 draft / apply / applied 语义；API 不把 FuseHide 的设置保存逻辑替换成通用立即写入。
- applied snapshot 位于 MediaProvider 的 DE 存储，provider 读取时需要同步到 FuseHide 的 DE 存储，否则会出现 `appliedAvailable=false`。
- 适配过程中发现 manifest id 写成 `fusehide`，安装目录和 `module.prop` 却是 `zygisk_fusehide`；已统一为 `zygisk_fusehide` 并消除 warning。
- 作者、描述通过单行命令读取 `module.prop`；多行 `cat` 经过 WebUI 桥接时只拿到第一行的现象已避开。
- provider 从 1.251 的 1.9 KB 增长到 1.255 的 4.3 KB，增加的部分主要用于 applied snapshot 同步、backup、runtime 和完整的 settings/provider 方法。

## 共同经验

1. API 核心保持通用；模块业务留在各自 provider。
2. manifest 的 id 应与安装目录和 `module.prop` 一致，避免 warning。
3. shell provider 体积小；Rust 等编译型 provider 会增加数百 KB 的 API 负载。
4. ZIP 压缩后的总大小不能直接衡量适配成本；需要同时看 provider、manifest、文件数量和功能变化。
5. 安装脚本必须把 manifest、provider 和 provider 依赖一起复制到模块目录。
6. WebUI 应只展示公共 API 结果，不复制模块业务页面。
7. 模块作者、描述等 `module.prop` 字段从真实安装目录读取；目录和 manifest id 不同时先解析真实目录。
