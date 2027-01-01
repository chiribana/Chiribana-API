# 公共管理请求与分页

本页说明 Rust 的 requests 模块与 Kotlin 的 ChiribanaRequests。它们复用[已有的返回类型](RESPONSES.md)及进程参数处理。每次调用最多启动一次 CLI，不会自动循环、重试或保存进度。全部管理调用需要 root。Kotlin 调用放在后台线程。

## 入口

| 用途 | Rust | Kotlin | 现有 CLI |
| --- | --- | --- | --- |
| 单模块日志 | LogQuery::query | LogQuery.query | logs.query |
| 单模块 JSONL | LogQuery::export | LogQuery.export | logs.export |
| 跨模块日志 | LogFilter::search | LogFilter.search | logs.search |
| 事件队列分页 | EventQuery::query | EventQuery.query | events.page |
| 任务历史分页 | TaskQuery::query | TaskQuery.query | tasks.page |
| 校验契约样例 | ContractSample::check | ContractSample.check | contracts.check |
| 创建诊断计划 | typed::ScheduleSpec::create | ChiribanaRequests.createSchedule | scheduler.create |

这些入口使用 API v1。原始 JSON 方法可继续使用。快照、备份、治理基线等需完整传回的对象仍使用原 JSON，避免重建时丢失扩展字段。旧版 CLI 可能返回 method_not_found。SDK 不会自动改调全量列表。部署前可用 commands.list 核对分页命令。

## 事件与任务分页

每次查询传一个不超过 16 KiB 的 JSON 对象。可选字段不用时省略，显式 null、重复字段和未知字段会被拒绝。limit 默认 32，支持 1 至 64。两项命令都不会执行提供方或更改队列和任务状态。

~~~sh
chiribana-api events.page '{"event":"demo:ping","status":"pending","since":0,"limit":20}'
chiribana-api tasks.page '{"state":"succeeded","limit":10}'
~~~

| 命令 | 顺序及起点 | 筛选 | 末页 |
| --- | --- | --- | --- |
| events.page | 按 seq 升序，严格大于 since，默认 0 | event 精确匹配，省略或 * 表示全部。status 可选 pending、delivered、confirmed、dead | cursor 为本次读取的最大已分配序号，即使没有匹配项也可能前进 |
| tasks.page | 按 id 降序，省略 before 从最新开始，指定时仅取更小的编号 | state 可选 queued、running、cancelling、cancelled、succeeded、timed_out、failed、interrupted | cursor 为 0。重新查询最新任务时省略 before |

返回对象包含 events 或 tasks 数组以及 cursor、more、gap。more 为 true 时用 cursor 覆盖同一筛选条件的 since 或 before。事件名称要求非空，最多 256 个 UTF-8 字节，不能包含 NUL。任务页省略 result，仅展示持久化时的状态。原有 tasks.list 仍会检查中断任务，events.queue 的位置参数不变。

gap 表示本页扫描过的编号范围内有记录已缺失，例如旧记录被移出队列。筛选跳过的现存记录不算缺口。SDK 将缺口标记为 gaps 中的 events 或 tasks。编号乱序、重复或超出已分配上限时拒绝返回该页。若历史重置导致 since 超过当前序号，返回 invalid_arguments，调用方核对数据来源后再从 0 开始。

各页独立读取本地文件，分页限制返回条数，不限制单条载荷的字节数。分页期间可能新增记录或发生状态变更。游标只跟踪编号，无法追踪已读记录后续的状态变化。切换筛选条件、刷新状态或更换数据来源时应重新查询首页。

Rust 返回的下一页请求借用当前页。事件末页的 checkpoint 可用于稍后继续检查新事件。

~~~rust
use chiribana_native::{requests::{EventQuery, EventStatus}, ProviderError};

fn pending(since: u64) -> Result<EventQuery, ProviderError> {
    let query = EventQuery { since, status: Some(EventStatus::Pending), ..Default::default() };
    let page = query.query()?;
    println!("{} events, more {}, gaps {:?}", page.data.len(), page.more, page.gaps);
    Ok(page.checkpoint)
}
~~~

Kotlin 可将 nextRequest() 返回的对象交给下一次翻页操作。到达历史末尾时返回 null。

~~~kotlin
import org.chiribana.api.native.ChiribanaRequests.TaskQuery
import org.chiribana.api.native.ChiribanaRequests.TaskState

fun older(query: TaskQuery = TaskQuery(state = TaskState.SUCCEEDED)): TaskQuery? {
    val page = query.query()
    println("Read " + page.data.size + " tasks, gaps " + page.gaps)
    return page.nextRequest()
}
~~~

## 读取一页日志

Rust 示例读取最新检查点之后最多 50 条日志。返回值的 data 是记录数组，gaps 是可能发生过日志轮转的来源。

~~~rust
use chiribana_native::{requests::LogQuery, ProviderError};

fn read_page(module: &str, since: u64) -> Result<u64, ProviderError> {
    let query = LogQuery { since, limit: 50, ..LogQuery::new(module) };
    let page = query.query()?;
    println!("{} records, gaps {:?}", page.data.len(), page.gaps);
    Ok(page.checkpoint.since)
}
~~~

Kotlin 示例保留跨模块的各自游标。data 中的记录含来源模块。下次加载可直接调用返回对象的 search()。

~~~kotlin
import org.chiribana.api.native.ChiribanaRequests.LogFilter

fun readPage(request: LogFilter): LogFilter {
    val page = request.search()
    println("Read " + page.data.size + " records, gaps " + page.gaps)
    return page.checkpoint
}
~~~

## 日志翻页与增量读取

- more 表示当前是否还有匹配数据。next_request() 或 nextRequest() 在末页返回 None 或 null，其他时候返回带新游标的请求。checkpoint 在末页仍然有效，供日后读取新增记录。每页处理成功后再保存检查点。
- 单来源查询和导出使用排他的 since 序号。导出页的 data 为 JSONL 字符串。跨模块搜索逐来源使用 cursors，按时间合并，保留各来源内部的序号顺序。不能用某条记录的时间或最大序号替代整张游标表。
- 页大小默认为 100，可选 1 至 256。最低级别默认为 debug。跨模块搜索接受 1 至 16 个不同来源，contains 最多 256 个 UTF-8 字节，游标必须属于所选来源。服务端还会独立校验模块及参数。
- 无匹配结果时检查点也可能前进。修改筛选条件后如需重查历史数据，应开启新查询。日志轮转造成的缺口无法从当前日志补回，gaps 标识受影响的来源。分页期间可能有新写入，每次读取均以当时的日志为准。
- SDK 拒绝来源错配、游标倒退、跨模块缺少游标、继续翻页时没有进展等异常响应，并返回 invalid_api_response。Kotlin 整数限于 Long 范围。

## 契约校验和诊断计划

ContractSample 的 args 是有序字符串数组。省略和显式空数组有不同含义。对需要检查参数的零参数方法传空数组。省略 data 表示不检查结果，显式 JSON null 则会检查结果。Rust 使用 Some(Value::Null)，Kotlin 使用 JSONObject.NULL。两个字段都省略时，SDK 返回 invalid_arguments。

ScheduleSpec 复用已存在的类型。Rust 的 to_json() 与 Kotlin 的 scheduleJson(spec) 只生成 JSON，create() 与 createSchedule(spec) 才会提交。首次延迟允许 0 至 2592000 秒，周期允许 10 至 2592000 秒，前置任务编号必须为正，重试次数为 0 至 3。可选字段为空时不发送，能否安排该诊断查询仍由 CLI 检查。
