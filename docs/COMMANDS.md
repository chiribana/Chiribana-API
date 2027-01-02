# 公共管理命令注册

[管理命令速查](COMMANDS-REFERENCE.md)涵盖已迁入统一注册表的命令。旧版治理命令的[独立速查](GOVERNANCE-REFERENCE.md)仍然保留。

## 查询已注册命令

~~~sh
chiribana-api commands.list
~~~

Rust SDK 调用 commands_list()，Kotlin SDK 调用 commandsList()。命令需要 root，仅返回编译时的目录，不加载业务清单或调用提供方。旧版可能返回 method_not_found。

响应仍使用 API v1 信封。data 中的 scope 为 management，requiresRoot 为 true，count 等于 commands 的长度。每项含 command、args、rust、kotlin、description。可选 timeout 表示 Kotlin 进程的等待秒数，默认 65。目录不包含内部处理函数或模块状态。命令是否登记不能证明某个模块可用。命令目录只涵盖已迁移的管理入口，其他命令仍按各自的协议使用。不要据此自动执行命令，部分入口会写入状态、触发调度或访问提供方。

aliases 是同一命令接受的其他名称，不单独计数。legacyExtra 为 true 时，旧 CLI 调用在已声明参数之后传入的额外实参会被忽略。新调用应遵循速查表的参数顺序和数量。

## 只读发现命令

模块、分组、服务声明和提供方状态共用管理命令注册表。七个入口均要求 root，读取本次请求的注册表，不执行提供方。命令出现在目录中不保证某个模块可用。

| CLI | 返回内容 | 兼容约定 |
| --- | --- | --- |
| `modules.list`、`modules.get` | 模块清单或单条记录，包含校验结果 | 缺少 ID 返回 invalid_arguments，空字符串沿用原来的查找逻辑 |
| `groups.list`、`groups.get` | 分组清单或单项定义与成员 | 缺少 ID 返回 invalid_arguments，未找到返回 group_not_found |
| `services.list`、`services.get` | 服务声明及可选探测信息 | get 严格要求一个非空模块 ID。模块存在但无服务时返回 service_not_found |
| `providers.health` | 提供方声明和入口可用性 | 省略参数列出全部，空字符串作为实际筛选条件，available 不代表实时健康状态 |

除 `services.get` 外，这些命令沿用旧 CLI 对尾部额外参数的处理。新 SDK 按表中签名调用。完整的 SDK 名称见[管理命令速查](COMMANDS-REFERENCE.md)。

## 组件查询

以下八个原有入口也通过管理命令注册表分派。命令需要 root，参数和返回值沿用 API v1。

- `menu.get` 接受分组 ID 和可选页面名。省略页面名时使用空字符串。部分页面会查询提供方。`hooks.list` 只列出扩展点声明。
- `apps.list`、`apps.detail`、`status.get` 和 `update.check` 查询指定模块。缺少模块 ID 时返回 `invalid_arguments` 和 `module id is required`。`apps.detail` 若仅缺少包名，则消息为 `package is required`。
- `logs.read` 和 `backup.export` 将模块 ID 后的参数按原顺序传给提供方。其余六条命令忽略末尾的额外参数。

## 配置、任务与事件

按页查询可用 `events.page` 与 `tasks.page`。两者各接受一个 JSON 对象，默认每页 32 条，最多 64 条。事件按序号递增，任务按编号递减。任务分页仅查看已保存状态，不核对中断任务。旧的队列和列表命令保持原有行为。详见[分页请求与游标](REQUESTS.md#事件与任务分页)。

- 配置快照包含模块、设置版本、修订号和可回滚字段的值。config.commit 按快照校验，config.transaction 可指定预期修订号。遇到 config_conflict 时重新读取快照并核对变更。config.validate 检查字段，config.migrate 仅预览迁移。config.history 返回修订记录和键名，config.rollback 只允许撤销最近一条尚未撤销的修订。Kotlin 提交、事务和回滚的等待上限为 180 秒。
- tasks.list 返回概要，任务结果从 tasks.get 读取。tasks.start 仍要求模块声明相应任务或查询。取消请求不保证任务立即停止。任务工作进程和进度上报保留各自的调用环境，未加入目录。
- events.queue 仅返回序号大于 since 的记录。省略 event 或传入星号可选择全部事件。status 支持 pending、delivered、confirmed、dead。events.dead 省略事件名时列出全部死信。events.confirm 是 events.ack 的别名。events.retry 与 events.retryDead 将记录重新排队，不会立即投递。事件发布、轮询和分发仍按原协议调用。

## 参数

args 保持传递顺序。每个参数有 name 和 type。命令行的 JSON 参数各占一个位置。不要把多个参数拼接成一段 shell 命令。公共 SDK 使用独立进程参数。

| 类型 | CLI 行为 | Rust | Kotlin |
| --- | --- | --- | --- |
| text | 要求非空字符串 | &str | String |
| raw | 原样传递，组件负责内容检查 | &str | String |
| document | 将 JSON 文本交给组件解析，保留其专用错误码。nonempty 为 true 时先拒绝空串 | &Value | JSONObject |
| object | CLI 解析 JSON，组件检查对象结构 | &Value | JSONObject |
| value | 任意合法 JSON 值，包含 null | &Value | Any? |
| u32 | 0 至 4294967295，设置版本还需通过组件检查 | u32 | Long |
| u64 | 无符号整数 | u64 | Long |
| size | 非负计数，另受组件上限约束 | usize | Int |
| rest | 末尾零个或多个字符串 | &[String] | vararg String |

default 是 CLI 和 Kotlin 的省略值，Rust 对这些参数沿用原有显式签名。optional 表示无默认值的末尾可省参数，Rust 使用 Option，Kotlin 使用可空类型。Kotlin 中的参数名默认取 name，可由参数的 kotlin 字段覆盖，以保留已使用的具名实参。storage.put 中显式 JSON null 是要写入的值，和省略可选修订号不同。

## 错误与兼容性

- 统一分派先检查 root，再检查实参数量。除标有 legacyExtra 的尾部兼容情形外，参数数量不符时返回 invalid_arguments。除保留旧消息的命令外，消息包含期望数量范围与实际数量，不回显参数内容。解析失败和业务错误由对应层返回。
- dashboard.snapshot、dashboard.runtime、diagnostics.summary、services.plan 以及五条 metrics 命令过去会把多余参数误报为 method_not_found。新版本对这些情况返回 invalid_arguments。未识别的命令仍返回 method_not_found。调用方请按错误码处理。
- 日志级别、修订号冲突、存储配额、备份完整性等仍由相应组件检查，保留专用错误码。backup.verify 只校验传入的归档和模块 ID，不再依赖加载设备上的模块目录。
- 新增两套 SDK 的目录查询、日志导出、末尾日志、统计开关和前台调度包装。旧 set_metrics_enabled 与 setMetricsEnabled 保留，内部调用新的开关方法。Kotlin 的备份应用等待上限仍为 180 秒，前台调度上限为 365 秒，调度参数范围仍为 1 至 300 秒。
- 日志与备份仍保留原生参数。公共命令的参数与模块内的方法契约是不同接口。contracts.diff 比较提供方声明，不比较 CLI 名称或 SDK 签名。

## 开发流程

每条登记命令还要在 spec/responses.json 的 returns 中引用对应的返回模型。models 定义原始字段与嵌套结构，errors 定义常见错误。生成器检查命令覆盖、模型引用、递归、字段名映射冲突和未使用定义，并同步生成 typed.rs、ChiribanaTyped.kt及[返回速查](RESPONSES-REFERENCE.md)。保留生成区两端的注释。详见[SDK 使用说明](RESPONSES.md)。

在 spec/commands.json 中维护命令名、参数、描述、Rust 与 Kotlin 方法名。handler 指向静态 Rust 函数。registry 决定是否向其注入当前模块注册表。若组件签名需要适配，在 crates/cli/src/management.rs 添加小型适配函数。标记 governance 的条目还会生成兼容文件 spec/governance.json 和独立治理速查。

aliases 与命令名共享命名空间，二者使用同一分派函数。legacyExtra 仅用来保留旧命令忽略额外实参的行为，不能和 rest 同时使用。内部 sdkGuard 为 snapshot 时，SDK 在启动进程前检查快照所属模块，Rust 另检查变更是否是对象。CLI 仍独立校验快照和变更。

生成器沿用旧脚本路径。直接编辑生成目录、SDK 标记区、旧版治理清单或生成文档，会被后续生成覆盖。运行以下检查时需要 Python 3.10+、rustfmt、Cargo 和 Node.js。

~~~text
python scripts/generate-governance.py
python scripts/generate-governance.py --check
python scripts/test-commands.py
cargo test --workspace
node scripts/webui-smoke.mjs
~~~

生成器检查重复标识、手写 SDK 方法重名、与旧分派冲突的命令名和别名、可选参数顺序、默认值类型及可变参数位置。更新声明后还需对照真实组件返回结构和错误行为进行测试。已注册命令在编译时绑定，不支持运行时加载任意处理函数。

迁移时同步移除 `main.rs` 的对应 match 分支和 `spec/cli-scopes.json` 中的名称。生成器按当前 Rust 源码格式检查保留分派的每个名称恰好归类一次。此表供维护和文档使用，不改变权限或调用路径。内部字段 `legacyArityError` 仅用于保留旧版参数数量错误消息，不通过 `commands.list` 输出。可填写一条通用消息，或为忽略额外参数的命令按必填参数顺序逐项填写缺参消息。

## SDK 兼容性检查

运行 python scripts/check-sdk.py 对照 spec/sdk-baseline.json。CI 先检查生成文件同步，再检查这份基线。可通过 --baseline 读取之前发布的管理 SDK 源码 ZIP，或通过 --output 保存 JSON 差异报告。检查 ZIP 时只读指定的源码和声明文件，不执行压缩包中的代码。

检查范围包括登记命令的参数顺序、默认值、可省参数、别名、校验标记、Rust 和 Kotlin 的 JSON 与类型化方法声明、返回模型字段与顺序、常见错误码、请求类型及方法。命令或字段移除、签名变化、模型字段变化按破坏性变更报告，退出码为 3。新增模型字段可能影响 Kotlin 构造函数和 Rust 结构体字面量，因此也需按破坏性变更复核。新增独立条目会单独列出，超时与错误码顺序变化标记为待复核。

这是针对项目源码格式的静态检查，无法验证运行行为、所有手写辅助函数或二进制兼容性。源码格式变化可能需要调整声明读取逻辑。仍需执行编译、SDK 解码和设备隔离测试。确认版本变更后可用 --snapshot 指定新文件生成候选基线，命令拒绝覆盖已有快照。审查差异后再更新仓库基线。
