# 服务、配置、任务与事件

这些扩展沿用 API v1。命令需要 root，返回结构见 [API 命令](API.md)。模块通过 chiribana.json 声明能力，注册表按调用重新加载。每个模块可独立采用其中一部分。不要将密钥、凭据或其他敏感材料放入任务结果、可回滚字段或事件中。

## 示例清单

以下示例使用默认入口 bin/chiribana-provider。应用前应实现声明的方法。示例中的事件由本模块发出并监听，用于演示过滤。accept 不应重复发出同一事件。

```json
{
  "api": 1,
  "id": "demo",
  "provides": {
    "status": {"methods":["get"], "queries":["get"], "moduleOnly":true},
    "service": {"methods":["health","reload"], "queries":["health"]},
    "reports": {"methods":["build"], "tasks":["build"], "timeoutMs":30000},
    "settings": {
      "methods":["values","set"],
      "transactionKeys":["limit","verbose"],
      "schema": {
        "schemaVersion":2,
        "commit":"immediate",
        "migrations":[{"from":1,"rename":{"oldLimit":"limit"}}],
        "fields":[
          {"id":"limit","type":"integer","min":1,"max":100},
          {"id":"verbose","type":"switch"}
        ]
      }
    },
    "events": {"methods":["accept"]}
  },
  "events": {
    "emits":["demo:ready"],
    "listens":["demo:ready"],
    "priorities":{"demo:ready":10},
    "filters":{"demo:ready":{"region":"local"}}
  }
}
```

## 服务

```sh
chiribana-api services.list
chiribana-api services.get demo
chiribana-api services.health demo
chiribana-api services.reload demo
```

列出有 service 声明或有可用探测声明的模块。list/get 只读清单。valid 表示注册有效性，probe 表示候选方法。health 优先使用 queries 里的 service.health，其次使用 status.get。两个方法都未声明时返回 probe_unavailable。探测结果包含 elapsedMs。调用失败时 reachable 为 false 并带 error。成功时 reachable 为 true，只有 provider 明确返回布尔 data.healthy 才有健康结论，缺省为 null。

services.start、services.stop、services.restart、services.reload 都接受一个模块 ID。仅转发 service.methods 明确列出的零参数操作。同模块生命周期操作互斥，冲突返回 service_busy。服务进程的创建、清理与就绪判断由模块负责。

## 配置

```sh
chiribana-api config.validate demo '{"limit":8,"verbose":true}'
chiribana-api config.migrate demo 1 '{"oldLimit":8}'
chiribana-api config.history demo
chiribana-api config.transaction demo '{"limit":8,"verbose":true}' 0
chiribana-api config.rollback demo 1
```

示例假定历史初始修订号为 0，写入确实改变配置。实际调用时应从 history.revision 取得当前修订号，从 history 数组取得要撤销的记录号。transaction 最后一个参数可省略。传入时若修订号过期会返回 config_conflict。该修订号跟踪事务日志，无法检测所有外部改动。

- validate 接受含 1 到 32 个字段、序列化后最多 32 KiB 的对象，核对类型、数值范围、选项、只读与禁用标志。配置有字段定义时，普通 config.set 同样执行校验。文本值支持原字符串与 JSON 字符串。
- 数组 schema 默认为版本 1。对象 schemaVersion 从 1 开始。每个 from 只允许一步，按版本逐步更名，最多 64 步。migrate 只预览，缺少步骤、目标键冲突或最终校验失败时终止。
- transaction 仅允许 settings.transactionKeys 声明的字段，要求同时提供 values 与 set。values 必须返回当前值对象，set 接受字段名和 JSON 编码的值。调用前后均要能读到这些字段。手动提交模式应读写暂存值，事务与回滚均不主动调用 config.apply。
- 写操作按模块加锁，竞争返回 config_busy。先记录 pending，仅保存所选字段的前后值，再逐项写入并读回。成功后标记 committed。值未改变时不新增日志。失败时尝试反向写回，恢复成功返回 transaction_reverted。历史保留最近八条，history 仅列出修订号、阶段、schemaVersion 和字段名。
- rollback 只撤销最新一条尚未撤销的记录。成功后标记 reverted 并增加修订号。遇到外部改值或 schema 版本变化时拒绝覆盖。pending 或 recovery_required 会阻止新的事务和普通 set、apply、restoreDefaults。先检查 history 和 config.values，确认原有 schema 与 provider 可用，再对该记录执行 rollback。冲突需要先在模块侧核对当前值。

这是单模块补偿机制。中间值可能被其他进程读到，直接调用 provider 或应用侧写入也不受此锁约束。已发出的事件和其他外部副作用无法一起撤销。

## 后台任务

```sh
chiribana-api tasks.start demo reports build
chiribana-api tasks.list
chiribana-api tasks.get 1
chiribana-api tasks.cancel 1
```

使用 start 返回的 id。任务必须同时列入 methods 和 queries 或 tasks，且无需参数。queries 仅用于只读查询。任务不能指定命令、可执行路径或附加参数。短时工作进程再次读取清单检查授权。最多同时活跃八项，历史共保留 64 条。列表隐藏结果，get 返回单条任务。超过 32 KiB 的结果仅保留 omitted 标志与原因。

queued 进入 running，成功到 succeeded，失败到 failed，超时到 timed_out。provider 可从 CHIRIBANA_TASK_ID 取得编号，用 Rust SDK 的 report_progress(percent) 或 tasks.progress <id> <percent> 上报 0 到 99 的非递减整数。成功才置 100。单次 provider 超时默认 5 秒，限制在 1 到 60 秒，任务执行期按 120 秒检查截止时间。

排队中可直接取消。运行中先进入 cancelling，工作进程检查到取消请求后停止其持有的子进程。取消与正常完成可能竞争，须再读最终状态。取消无法撤销已执行的操作，也无法保证停止独立派生进程。读取或调度时，运行任务丢失工作进程锁、或排队超过 30 秒仍没有工作进程时，将标记 interrupted，不自动重放。系统可能回收后台进程，调用方需检查最终结果。

## 事件

```sh
chiribana-api events.subscriptions
chiribana-api events.emit demo demo:ready '{"region":"local"}' sample-1
chiribana-api events.queue 0 '*' pending
chiribana-api events.dispatchAsync demo:ready
chiribana-api events.summary
chiribana-api events.dead demo:ready
chiribana-api events.ack 1
```

- queue [since] [event|*] [pending|delivered|confirmed|dead] 仅返回序号大于 since 的记录。summary 提供分组计数以及待确认和死信的元数据，不包含 payload。dead [event] 提供完整死信。
- filters 仅用于已监听事件。过滤器的每个键必须与 payload 顶层同名字段按 JSON 值精确相等。按优先级从高到低调用 events.accept，优先级相同按模块 ID 排序。无匹配订阅者时自动确认。
- dispatch [event] 执行一轮。dispatchAsync [event] 返回任务，按开始时队列最大序号处理，后续新增事件留到下次。失败后间隔 250 和 500 毫秒重试，累计三次失败后转为死信。任务成功表示完成分发流程，仍需检查结果中的 dead 数量。
- 每个成功订阅者单独写入检查点，失败重试跳过这些订阅者。处理成功后、记录落盘前仍可能崩溃，监听器需要自行保证幂等。派发期间其他派发、重排和确认可能返回 event_dispatch_busy。
- ack 或 confirm 确认已投递事件。retryDead <seq> 仅将死信重新排队，状态过期返回 event_not_dead。retry <seq> 可重排任何未确认事件，对已投递事件会清空检查点、重放全部监听器。重排后需要另行分发。
- 最多保存 256 条，队满时只淘汰已确认记录，否则返回 event_queue_full。先确认已处理事件，或修复失败的监听器后重试、分发、确认。幂等键限 128 字节，只在记录保留期间按来源、事件名和键去重。

## 持久化和验证

事件、任务和本地日志的记录编号必须非零、严格递增，且不能超过文件中已分配的最大编号。淘汰造成的编号缺口允许保留。查询、写入和任务中断恢复都先检查完整编号序列。事件文件缺少 next_seq 或 events 时也视为损坏。文件不存在时仍按空历史处理。

事件历史无效返回 `event_store_invalid`，任务或日志历史无效返回 `state_invalid`。日志文件内的未知级别属于状态错误，调用者传入未知级别仍返回 `invalid_log_level`。遇到损坏时先保留原文件，在停止相关写入后核对备份，避免反复重试。诊断摘要仍会显示可用组件及任务、事件的错误码。

为给持久化结构与响应保留嵌套空间，新事件 payload 最多允许 120 层对象或数组。超过上限返回 `value_too_deep`，同批事件不会写入。任务或监听器执行成功后，若包含 provider 信息的结果超过 120 层，保存 `{"omitted":true,"reason":"result_too_deep"}`，保留成功状态。SDK 和宿主还可能有独立的解析上限。

默认状态目录为 /data/adb/chiribana。CHIRIBANA_STATE_DIR 可覆盖目录，CHIRIBANA_EVENTS_FILE 单独覆盖事件文件。仅使用可信目录。Unix 下新建状态文件权限为 0600，写入使用独立锁文件和同目录原子替换。root 模块共享权限，调用者声明无法形成安全隔离。

在 API 仓库运行 cargo test --workspace 和 node scripts/webui-smoke.mjs。centers 联测用临时目录和独立模拟 provider，覆盖真实子进程、恢复、故障补偿、取消、队列容量及监听器重试。设备端还需验证宿主进程回收、服务权限与手动提交语义。

## 服务依赖与被动诊断

在 provides.service 下声明可选的 dependsOn。例如，下面的服务在激活前要求 cache 和 indexer 都已注册为有效服务。

```json
{"service":{"methods":["start","stop","reload"],"dependsOn":["cache","indexer"]}}
```

dependsOn 是按模块 ID 指定的服务依赖，最多 64 个且不重复。原有 requires 仍用于按能力路由。仅提供 status.get 查询的服务也能参与依赖图。

- services.plan [module] 返回 valid、order、blocked 和 issues。省略模块时覆盖全部声明服务。顺序遵循依赖优先，多个独立根按模块 ID 排列，直接依赖按声明顺序遍历，共享依赖仅列一次。缺失模块、无效模块、缺少服务声明或循环会阻断相关分支。cycle 带完整闭环路径。
- services.start、restart、reload 的依赖图无效时返回 service_dependency_failed。仍可停止服务或读取状态。计划只校验声明，无法证明各服务进程已启动或就绪，也不会自动启停依赖。生命周期操作不接受 tasks.start 转发。直接调用底层 provider 的 root 客户端自行承担协调责任。
- diagnostics.summary 汇总模块和 provider 数量、入口可用性问题、配置恢复需求、服务依赖、任务计数、事件计数和 Zygisk 声明冲突数。报告不执行 provider，不含配置值、事件载荷或任务结果。存储损坏时记录组件错误，其余数据仍可用。任务计数基于已保存记录，主动检查中断请使用 tasks.list。无问题记录不代表全部服务健康。

## 批量编辑

config.snapshot <module> 在模块锁内读取 transactionKeys，对应 1 到 32 个可回滚字段。返回 module、schemaVersion、revision、values。客户端只在内存保留快照，编辑完成后调用 config.commit <module> <snapshot-json> <patch-json>。使用返回的 data 对象作为 snapshot，patch 仅包含已改变的字段。

```sh
chiribana-api config.snapshot demo
chiribana-api config.commit demo '{"module":"demo","schemaVersion":2,"revision":0,"values":{"limit":8,"verbose":false}}' '{"limit":9,"verbose":true}'
```

提交要求模块、schema 版本、事务修订号和本次所选字段的旧值都匹配。普通 config.set 不改变事务修订号，所选值比较也能发现此类修改。发生 config_conflict 后重新读取，核对最新配置再决定是否提交。提交与撤销沿用单模块补偿机制。快照属于并发检查参数，不能用作授权凭据。

## 公共 SDK

下表方法在调用线程执行，不要阻塞 Android 主线程。管理命令保持 root 校验。Rust 返回 Result，Kotlin 对协议中的失败响应抛出 ChiribanaNative.ApiFailure，code 保留 API 错误码。Kotlin emitEvent 保持布尔返回方式，同时检查进程退出码和 v1 回执。Kotlin 单次读取上限为 1 MiB，默认等待 65 秒，批量提交等待 180 秒。超时后应先核对状态。

| 功能 | Rust | Kotlin |
| --- | --- | --- |
| 被动诊断 | diagnostics | diagnostics |
| 依赖计划与健康 | service_plan、service_health | servicePlan、serviceHealth |
| 任务 | start_task、task、cancel_task、report_progress | startTask、task、cancelTask、reportProgress |
| 配置快照与提交 | config_snapshot、commit_config | configSnapshot、commitConfig |

两端均接受 CHIRIBANA_API_BINARY 指定的 CLI 路径。按模块显式调用，不会动态解释 shell 命令。测试示例位于 crates/native-sdk/examples/management.rs 和 android-sdk/src/test/java/org/chiribana/api/native/ManagementSmoke.kt，要求隔离注册表只包含一个只读状态服务。
