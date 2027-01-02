# 模块调用权限、版本、依赖与方法契约

八个只读命令沿用 API v1 信封，均需 root。签名、参数顺序和 SDK 名称见[生成的速查表](GOVERNANCE-REFERENCE.md)。用 `chiribana-api governance.report` 读取治理报告。报告只检查本地声明，不执行 provider。

## 示例

提供方文件 chiribana.json

~~~json
{
  "api": 1,
  "id": "sample",
  "provides": {
    "monitor": {
      "entry": "bin/monitor",
      "version": "1.2.0",
      "methods": ["read", "details"],
      "queries": ["read"],
      "allowedCallers": ["client"],
      "contracts": {
        "read": {
          "args": [],
          "result": "object",
          "required": {"healthy": "boolean"}
        },
        "details": {
          "args": ["integer", "boolean"],
          "result": "array",
          "deprecated": true
        }
      }
    }
  }
}
~~~

调用方文件 chiribana.json

~~~json
{
  "api": 1,
  "id": "client",
  "requires": ["monitor"],
  "imports": {
    "monitor": {"methods": ["read"], "version": "^1.2"}
  }
}
~~~

Android shell 示例。检查真实路由需要存在提供方入口。离线契约检查只需有效清单。

~~~sh
API=/data/adb/modules/chiribana_api/bin/chiribana-api
$API governance.report
$API permissions.audit
$API permissions.check client monitor read
$API permissions.check client monitor details
CHIRIBANA_CALLER=client $API versions.resolve monitor read '>=1, <2'
$API dependencies.graph
$API contracts.list
$API contracts.check sample monitor read '{"args":[],"data":{"healthy":true}}'
~~~

## 授权范围

1. 在 capability.call、capability.resolve、versions.resolve 的全局路由中，moduleOnly 永远不参与选择。调用方通过 CHIRIBANA_CALLER 声明。permissions.check 使用传入的模块 ID。无效调用方被拒绝。
2. 缺省 imports 沿用 v1 的 requires、optionalRequires 和分组能力。显式 imports 切换到方法白名单。键必须与 requires 和 optionalRequires 的并集一致，每项指定非空、不重复的方法列表。分组不再自动授予其他能力。空对象表示不申请任何跨模块全局调用。
3. provider 可选 allowedCallers 进一步限定调用方，最多 128 个不同模块 ID。空数组关闭该 provider 的全局路由。指定名单时未提供调用方也会被拒绝。imports、allowedCallers 和版本要求不能显式设为 null。
4. permissions.check 返回 allowed 布尔值。拒绝时 code 可区分权限、版本、方法、入口不可用或优先级冲突。permissions.audit 是授权配置快照，列出 legacy_scope、unversioned、wildcard_methods 等风险提示，不保存访问日志。governance.report 同时返回 permissions、dependencies 和 contracts 三部分。
5. 调用方 ID 来自环境，具有 root 权限的进程可以自行设置。此约定只约束合作模块的全局路由。明确指定模块的管理入口（如 provider.call、services、tasks、providers.query）仍由 root 控制，并使用各自已有的检查。它们不受全局导入白名单约束。实际隔离仍需要操作系统身份和权限机制。具名调用或显式使用 imports 的模块启动 provider 时，子进程中的调用方 ID 更新为当前提供方，避免继承上游模块权限。

## 版本与依赖

- provider.version 描述接口，模块版本和 API 信封版本各自独立。约束使用 Cargo 的 SemVer 语法，如 ^1.2、=1.2.3、>=1.2, <2。裸 1.2 等同 ^1.2。提供方纯数字的 1 和 1.2 分别按 1.0.0 和 1.2.0 比较。预发布版遵循 semver 库规则。
- 未设置版本约束时保留旧版无版本或非规范版本声明。只要指定了范围（包括星号），未声明或不可解析版本的提供方就不能满足要求。versions.resolve 同时应用调用方自身范围和本次范围。不会向后续请求保存选择，实际调用的约束需写进 imports。
- 筛选方法、调用方和版本后，在可用入口中选择优先级最高者。最高优先级并列仍返回 ambiguous_provider。版本号大小不改变既有优先级规则。明确导入多种方法时，同一个候选必须能够提供全部方法。旧版空 methods 仍按通配处理。
- dependencies.graph 只检查声明。满足某项必需依赖需要至少一个自身依赖已满足、方法与版本兼容且允许该调用方的全局提供方。使用队列从无必需依赖模块开始推导，不可解的必需环及其下游被阻断。可选缺失只产生警告。有独立替代提供方时不因某个候选形成环就阻止启动。
- edges 中的 satisfiedBy 表示证明该依赖可满足的一个候选。order 是一种可行的声明顺序。真实调用还需考虑文件可用性和优先级冲突。cycles 最多列出 64 条未解环示例，blocked 包含所有被阻断的模块。服务 dependsOn 和 Zygisk 声明继续单独检查。
- 版本与方法错误包括 invalid_version_range、version_mismatch、invalid_import、invalid_callers、method_not_allowed、capability_denied。缺少显式 caller 时，未限定 allowedCallers 的全局 provider 保留原有管理员行为。

## 公共目录覆盖审计

离线示例 `inspect` 的 `coverage` 字段按 `spec/capabilities.common.json` 统计有效清单。它复用核心的契约和版本解析逻辑，只检查声明。设备上的 `governance.report` 和 v1 SDK 返回结构保持不变。

准备一个测试目录，每个子目录放一份 `chiribana.json`。在 API 仓库根目录执行以下命令。可选的第二个路径参数指向旧版 `governance.report` 的 data。

~~~sh
cargo run --locked --offline -p chiribana-core --example inspect -- ./sample-modules
~~~

- `catalogMethods` 是目录中的能力与方法组合数。`listed` 按模块、能力、方法三项匹配每一份实现声明。同一方法由两个模块提供就计两项。目录里的空缺方法不计入实现声明总数。
- `full` 表示支持校验声明的输入和成功返回值，`resultOnly` 只检查成功返回值，`missing` 未登记契约。完整契约不保证业务语义、授权或实际运行结果正确。
- `outside` 单列目录外的方法。通配声明只计入 `wildcards`，不会推断它提供了哪些方法。无效模块列在 `excludedModules`。重复方法会让离线审计失败，避免重复计数。
- `providers` 按模块与能力排序，记录每个方法的声明来源、废弃标志和目录归属。`moduleOnly` 仍单独列出，进入公共目录不等于获得跨模块调用权限。
- `versions` 按提供方计一次，`listedVersions` 只统计至少一个显式方法在目录内的提供方。一个提供方同时有目录内外方法也只计一次。

### 提供方版本声明规范

| 状态 | 示例 | 处理 |
| --- | --- | --- |
| canonical | `1.2.0`、`1.2.0-rc.1` | 保留完整 SemVer，新增声明推荐采用三段式 |
| shorthand | `1`、`1.2` | v1 保留历史写法，分别规范化为 `1.0.0`、`1.2.0` |
| missing | 缺字段或空字符串 | 未声明，不自动推断为 `1.0.0` |
| invalid | `v1`、`01.2` | 兼容旧版无范围调用，不能用于满足显式版本约束 |

版本属于单个能力提供方，不能照搬安装包版本、API 协议号或共享契约名的后缀。首次补版本应核对所有已声明方法的输入、成功和失败返回及旧调用行为。多个提供方可以支持不同的方法子集，调用方仍需声明所需方法。新增版本后，原先因缺版本而不满足范围的候选可能参与选择，应复核现有依赖和同优先级冲突。

为已发布的 `1.x` 提供方增加向后兼容的功能时递增次版本，兼容性修复递增修订号。删除方法、缩小入参范围、取消既有返回保证等变更应先做迁移评审。同一主版本内优先新增方法并保留旧行为。给旧的 `resultOnly` 补固定入参限制也可能破坏调用。版本提升不会抹去 `contracts.diff` 的破坏性差异。

## 契约校验

provider.contracts 和 provider.extendedContracts 都按方法名指定共享引用或内联定义。方法必须在 methods 中。两处不能重复声明同一方法。新版本对两处执行相同的验证。第六、七轮会忽略 extendedContracts，可以用它为旧方法补充校验。需要强制执行的约束应使用 contracts，并核实运行环境支持相应语法。扩展声明不应承担安全控制或授权职责。

args 为必填的必需参数类型数组，optionalArgs 定义紧随其后的可选位置参数。rest 是剩余参数的统一类型。解析时依次填充必需参数、可选参数和剩余参数。可选位置不能跳过。带参数校验的方法最多接受 32 个实参，声明 rest 时需至少预留一个位置。queries 和 tasks 仅接受固定零参数契约。deprecated 只提示迁移，不禁用方法。

result 指定成功响应的 data 类型。result 为 object 时可在 required 中指定必需字段。参数类型和 required 字段类型均可以是下表中的字符串，也可以用非空对象递归描述必需字段。嵌套对象可带额外字段。各层键名不能为空。单个方法全部参数和返回值共最多声明 64 个字段，最多 8 层对象。required 本身计一层。限制针对契约声明，array 仅校验容器类型。

| 类型 | 参数解析与返回值 |
| --- | --- |
| string | 参数按原始字符串传递，返回值为 JSON 字符串 |
| number、integer | JSON 数字，integer 仅接受可表示为 i64 或 u64 的整数 |
| object、array、boolean、null | 对应 JSON 类型，显式 null 与缺失字段分别处理 |

### 可选参数与嵌套对象

下面的示例可放在 provider 的 contracts 下。调用方传入一个 JSON 对象字符串，随后可传布尔值字符串和任意个整数参数，受总数上限约束。成功响应必须含整数 report.totals.count。

~~~json
{
  "lookup": {
    "args": [{"filter":{"page":"integer"}}],
    "optionalArgs": ["boolean"],
    "rest": "integer",
    "result": "object",
    "required": {"report":{"totals":{"count":"integer"}}}
  }
}
~~~

contracts.check 的 sample 只允许 args 与 data。常规契约要求 args 为原始字符串数组，data 可省略。以下是两份合法的独立样例。

~~~json
{"args":["{\"filter\":{\"page\":2}}"]}
~~~

~~~json
{"args":["{\"filter\":{\"page\":2}}","true","10","20"],"data":{"report":{"totals":{"count":5}}}}
~~~

### 保留历史参数的返回值校验

对于已支持透传参数的读方法，可声明 args 为空数组并显式设置 resultOnly 为 true。此时不会限定实参数量或解释其类型，仍拒绝含 NUL 的参数。不能同时指定非空 args、非空 optionalArgs 或 rest。常规的 args 空数组仍表示严格零参数。示例为 provider 片段。

~~~json
{
  "methods": ["read"],
  "extendedContracts": {"read": "logs.read.text.v1"}
}
~~~

此类方法的离线检查必须传入 data，可以省略 args。若提供 args，它仍然必须是字符串数组。下列日志样例只用合成数据。

~~~json
{"data":{"value":"ok","size":2,"lines":1,"truncated":false}}
~~~

| 仅返回值的共享引用 | data 的最低要求 |
| --- | --- |
| logs.read.text.v1 | 对象，value 为字符串，size 和 lines 为整数，truncated 为布尔值 |
| backup.export.object.v1 | 对象，不要求特定包装格式 |
| backup.export.envelope.v1 | 对象，format 为整数，module 为字符串，payload 为对象 |

契约只检查类型和字段存在性。它不核对实际字节数、备份来源或格式版本的取值，也不执行导入、还原或迁移。不要把实际日志、备份内容或秘密放入命令行测试样例。

contracts.check 返回 checkedArguments 和 checkedResult，分别说明是否验证了输入类型与输出结构。旧版可能缺少 checkedArguments。未声明契约返回 contract_missing。实际调用在启动前校验输入，在接收附带事件前校验成功结果。错误分别为 contract_arguments 和 contract_result。输出校验无法撤销提供方已完成的外部操作。无契约方法保留原行为。

共享定义由 spec/contracts.json 编译进核心。status.get.v1 要求零参数和对象返回值。metrics.get.v1 另要求 stats 为对象。引用示例为 "contracts": {"get":"status.get.v1"}。

### 公共管理契约与兼容性

contracts.list 及 governance.report 的 contracts 部分保留原字段，并增加按模块 ID 排序的 modules。每项含 module、declaredMethods、covered、unversionedProviders。只计有效模块的显式方法，通配声明不推算方法数量。covered 包含所有已声明契约的方法，resultOnly 是其中仅校验返回值的方法数。旧版可能没有 resultOnly。覆盖仅指已声明契约，不表示实际调用成功。旧版可能缺少 modules，界面此时保留总数和契约详情。

下表中的共享契约均要求固定零参数，成功时 data 为对象。提供方自己的扩展字段可以通过内联契约额外约束。

| 共享引用 | 公共必需字段 |
| --- | --- |
| settings.values.v1 | 无 |
| settings.applied.v1 | 无 |
| runtime.status.v1 | 无 |
| update.check.v1 | version 为字符串 |
| update.preflight.v1 | supported 为布尔值 |

共享引用需要本机 CLI 已包含对应定义。若要让只内置 status.get.v1 和 metrics.get.v1 的旧版也执行固定参数校验，可把旧语法支持的定义直接内联，例如 "contracts": {"values":{"args":[],"result":"object"}}。当前版本遇到未知引用会使清单无效。旧版在 contracts 中遇到新字段也可能拒绝清单。不要将需要转发可变参数的方法声明为零参数。方法契约不会自动授予 queries、tasks 或跨模块调用权限。

## 接口版本对比

contracts.diff 接受一个 JSON 参数 baseline，内容为历史 governance.report 响应的 data 对象，最多 64 KiB。新报告在 permissions.modules 每个 provider 中增加 version。旧报告缺少此字段时，比较器从同一 provider 的方法契约回填。缺少记录时不推断版本回退。版本空字符串表示当时未声明。unknownBaselineVersions 统计无法恢复历史版本记录的共有 provider 数量。

比较键为模块、能力、方法。permissions.modules 提供全部显式方法，contracts.contracts 提供已解析的契约。单独的 contracts.list 缺少未声明契约的方法，不能作为基线。模块 ID、方法列表和声明数量必须一致。无效基线返回 invalid_baseline，超长返回 baseline_too_large。部分宿主对命令长度有更低的限制。只传入可信的历史声明，避免把配置内容或秘密放入命令行。

| 级别 | 典型变化 |
| --- | --- |
| breaking | 移除提供方、方法或契约，通配改为限定列表，收紧已声明参数，返回值不再满足历史保证，失去有效版本 |
| review | 新增契约、标记废弃、取消参数校验、引入通配、版本回退、主版本改变、模块无效或已停用 |
| compatible | 增加提供方或方法，放宽输入类型，补充返回字段，添加版本或同一主版本内向前升级 |

旧调用可接受的所有参数都应保留。新增可选参数通常兼容，如果占用了原先可变参数的位置，还需要检查该位置的类型。顶层 string 参数接受任意不含 NUL 的原始字符串，嵌套 string 字段只接受 JSON 字符串。返回值沿相反方向判断，原来保证 number 的字段现在保证 integer 可以兼容，反向变化会丢失整数保证。对象允许额外字段。仅校验返回值改为限定输入，会被标为收紧历史参数。

changes 每项包含 severity、code 和涉及的声明。breaking、review、compatible 是发现项数，同一方法可以有多项变化。明确移除整个提供方时只报告一次。majorIncreased 仅在两端版本都可解析时给出布尔值。withoutMajorIncrease 汇总可判断且主版本未增加的破坏性项。升级主版本不会抹去接口变化。版本比较沿用本项目的 SemVer 解析，不能证明所有调用方的特定版本范围仍可满足。

只比较方法声明、已解析的输入输出结构和提供方版本。调用权限、路由优先级、传输实现、查询和任务授权、业务语义不在对比范围内。无契约方法可识别增删，无法判断参数或结果变化。首次补充契约需人工复核。此命令只读，不会执行提供方或自动阻止安装。

Rust SDK 使用 contracts_diff(&baseline)，Kotlin SDK 使用 contractsDiff(baseline)。在包含联测脚本的工作区根目录，可将上一次的静态审计文件作为基线进行比较。

~~~text
python verify-integration.py --baseline previous.json --audit current.json --diff changes.json --fail-on-breaking
~~~

--fail-on-breaking 使破坏性变更返回退出码 3。输入文件和两个输出文件必须使用不同路径。待复核项单独列出，不会单独触发退出码 3。

## 开发流程

在 API 根目录修改 spec/commands.json 后运行 python scripts/generate-governance.py。该脚本同步 CLI 分派和参数数量、Rust 与 Kotlin SDK 包装、速查文档、治理命令兼容清单 spec/governance.json 及清单 Schema 的共享契约引用列表。完整步骤见[公共管理命令注册](COMMANDS.md)。新增行为还需实现对应 Rust 处理函数。--check 模式验证生成结果，无需改写文件。工作流使用 Python 3.10+ 和 rustfmt。运行 cargo test --workspace、node scripts/webui-smoke.mjs 检查实际行为。父目录的 python verify-integration.py --audit governance-audit-round10.json 可以从五份真实清单重新生成静态审计结果。
