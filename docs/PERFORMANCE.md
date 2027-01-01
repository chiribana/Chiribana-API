# 调用统计和诊断计划

所有命令使用 v1 JSON 响应并要求 root。示例在 Android shell 中运行，API 指向模块目录下的 bin/chiribana-api。以下功能无需常驻服务。默认不采集，不自动创建计划。

## 一次读取多项数据

| 命令 | data 内容 |
| --- | --- |
| dashboard.snapshot | 以 modules.list、groups.list、system.info、zygisk.status、zygisk.plan 为键，值为各命令原有的 data。只扫描一次注册表。 |
| dashboard.runtime | 以 diagnostics.summary、services.list、tasks.list、events.summary、metrics.summary、scheduler.list 为键，每项是含 data 或 error 的对象。单项损坏时可以读取其他项。 |

运行页复用同一批任务及事件数据生成摘要。tasks.list 保留原有孤立任务核对行为。两个入口均不执行 provider，不触发计划。一次请求内复用注册表，后续请求重新读取模块状态。原有独立命令保留。

## 本地采样

~~~sh
API=/data/adb/modules/chiribana_api/bin/chiribana-api
$API metrics.enable
$API modules.list
$API metrics.summary
$API metrics.trend
$API metrics.disable
$API metrics.clear
~~~

- metrics.enable 和 metrics.disable 切换开关。关闭保留样本。metrics.clear 只清空样本。
- summary 和 trend 返回 enabled、samples、capacity 和 groups。每组有 operation、calls、failures、timeouts、successRate（0 到 1）、meanUs、p50Us、p95Us、p99Us。超时计入失败。分位数使用向上取整的秩，时长单位为微秒。trend 按 Unix 时间的自然分钟分组，minuteMs 是分钟起点的毫秒值。没有样本的时间段不生成记录。
- cli: 命令统计从分派到返回的耗时，排除进程启动、最终写出和自身样本写入。metrics.*、dashboard.runtime、内部 tasks.worker 和 method_not_found 结果不采集。provider:exec 和 provider:app_process 分别统计两种传输，从调用开始至返回协议结果。一次 CLI 请求可能调用多个 provider，两层样本不能相加当作请求数。健康探测的外层请求可以成功，即使内层不可达。健康布尔值不决定传输成功率。
- 仅保留操作标签、完成时间、耗时、成功和超时标记。不收集参数、模块 ID、响应内容或错误文本。模块自己的 metrics.get 保留原有语义。
- CHIRIBANA_STATE_DIR 下 metrics-enabled.json 保存开关。metrics.ring 使用 8 字节小端计数和 256 个 192 字节定长 JSON 槽位，最多占用 49160 字节。每条样本只更新一个槽位和计数。采样使用非阻塞锁，不强制刷盘。锁冲突、存储异常或崩溃可能丢样，业务结果不受影响。文件损坏时查询报告错误，可用 metrics.clear 重建样本文件。统计适合短期测量，不能替代审计日志。

## 显式调度

~~~sh
$API scheduler.create '{"module":"demo","capability":"status","method":"get","delaySec":3,"everySec":60,"retries":2}'
$API scheduler.list
$API scheduler.tick
$API scheduler.run 10
$API scheduler.pause 1
$API scheduler.resume 1
$API scheduler.remove 1
~~~

把 demo 和 1 替换为已注册模块和返回的计划编号。create 接收单个 JSON 对象，拒绝额外字段。计划上限为 32 个，完成的一次性计划也占用名额，可手动移除。

| 字段 | 说明 |
| --- | --- |
| module、capability、method | 必填。仅支持有效模块在 queries 明确声明的 status.get、service.health、metrics.get。调用无参数。 |
| delaySec | 从创建起延迟 0 至 2592000 秒，缺省为 0。 |
| everySec | 省略时为一次性。设为 10 至 2592000 秒时，在核对上次结果后按此间隔重新计时。错过多轮只提交一次。 |
| afterTask | 可选的现有任务正整数 ID。首次执行还需该任务成功。失败、取消或记录已淘汰时以 dependency_failed 结束计划。 |
| retries | 每轮额外重试 0 至 3 次，缺省为 0。执行失败、超时或启动失败依次等待 5、10、20 秒。 |

tick 核对已提交任务，返回 started（schedule 和 task 编号对）与 plans。run 接受 1 至 300 秒，前台约每秒检查一次，结束时再检查一次并汇总本次提交。文件操作和进程启动可能延长返回时间。没有自启动、常驻循环或隐式轮询。没有调用 tick 或 run 时，计划不会自动执行。设备时钟变化会影响 nextMs。

list 只读上次保存的记录。paused 表示暂停，waiting 表示等待依赖。taskId 非空时可用 tasks.get 查询任务，last 为上次核对结果，nextMs 为下次最早提交的 Unix 毫秒数。暂停和移除仅影响以后的提交，取消已发任务使用 tasks.cancel。恢复不会重置已完成的一次性计划。

计划文件 scheduler.json 使用独占锁。竞争时返回 scheduler_busy。每个计划一次只挂一个任务，同一查询的不同计划相互独立。共享任务中心的 8 个活跃名额和 64 条历史，到达上限时待下一次检查。先保存任务编号再启动 worker，worker 会重新加载清单并复核权限。到期时权限已撤回则暂停。取消、中断或任务记录已过期不会重放原轮次。模块自己负责兑现只读查询约定，API 不沙箱化第三方进程。

## SDK

Rust 和 Kotlin 分别采用下划线和驼峰命名。例如 dashboard_snapshot / dashboardSnapshot、metrics_summary / metricsSummary、set_metrics_enabled / setMetricsEnabled、create_schedule / createSchedule、tick_schedules / tickSchedules。另有趋势、清空、列出、暂停、恢复和移除方法。长时间前台运行使用 CLI 的 scheduler.run。
