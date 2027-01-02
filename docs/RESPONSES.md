# 公共管理 SDK 返回类型

[返回字段与常见错误速查](RESPONSES-REFERENCE.md)由 spec/responses.json 与 spec/commands.json 生成。CLI 继续使用 API v1。类型化入口复用 JSON SDK，只调用一次命令。输入参数、默认值和原有校验沿用 JSON SDK。两个 SDK 都保留 JSON 接口，便于读取尚未建模的扩展字段。

[类型化请求和分页](REQUESTS.md)介绍日志查询与导出、事件与任务分页、契约样例和诊断计划的输入。

## 获取源码

解压 Chiribana-Management-SDK-source.zip。Rust 使用 crates/native-sdk 作为 Cargo 路径依赖，包名为 chiribana-native。请包含整个 crate。Android 工程将 android-sdk/src/main/java 中的三个 Kotlin 文件一起加入对应源码集，使用 Android 提供的 org.json。源码包用于开发，无需安装到设备。模块安装包本身不会替换现有工程中使用的 SDK 源码。

## 模块与服务声明

Rust 的 `typed::get_module` 与 Kotlin 的 `ChiribanaTyped.getModule` 返回 ModuleInfo。分组详情对应 GroupInfo。列表仍将单条模块和分组保留为原始对象，以兼容旧版 SDK 的列表字段。查询单个服务声明用 `typed::get_service_info` 或 `ChiribanaTyped.getServiceInfo`。原有的 `ChiribanaNative.getService` 继续用于 Android 系统服务。

查询提供方状态可使用 `typed::provider_health(None)` 或 `ChiribanaTyped.providerHealth()`。提供能力名称时仅返回匹配项。ProviderInfo 的 JSON 字段 `class` 对应 Rust 的 `class` 和 Kotlin 的 `className`，避免与 JVM 的 getClass 冲突。字段缺失或为 null 时保留为空。旧版 CLI 可能支持查询命令但没有在管理目录列出它们。

## 组件查询结果

`apps.list`、`apps.detail`、`status.get`、`logs.read`、`backup.export` 和 `update.check` 的成功响应在外层 `data` 中返回 `ProviderReply`。其中 `capability`、`method` 和 `provider` 标识本次调用，内层 `data` 保留提供方返回的任意 JSON 值。显式的 JSON `null` 有效，缺少该字段则解码失败。

`menu.get` 返回 `MenuPage`，`hooks.list` 返回包含 `HookInfo` 的 `HookList`。完整字段见[返回速查](RESPONSES-REFERENCE.md)。

## Rust

~~~rust
use chiribana_native::{typed, ProviderError};

fn dead_count() -> Result<u64, ProviderError> {
    Ok(typed::event_summary()?.counts.dead)
}
~~~

原函数 event_summary() 返回 serde_json::Value。若已有成功响应的 data，可直接使用 typed::EventSummary::try_from(data)，无需重新执行命令。typed::error_code(&err.code) 返回 Option<typed::ErrorCode>。例如 config_conflict 对应 Some(typed::ErrorCode::ConfigConflict)。遇到 None 时请保留 err.code 和 err.message。

## Kotlin

~~~kotlin
import org.chiribana.api.native.ChiribanaTyped

fun deadCount(): Long = ChiribanaTyped.eventSummary().counts.dead
~~~

在后台线程使用 SDK。ChiribanaNative.eventSummary() 仍返回 JSONObject。已有成功响应的 data 可以交给 ChiribanaTyped.EventSummary.fromJson(data)。捕获 ChiribanaNative.ApiFailure 后用 ChiribanaTyped.errorCode(error.code) 获取枚举。未登记的错误码返回 null，原始 code 和 message 保留在异常中。

## 类型与兼容

| 声明 | Rust | Kotlin | 语义 |
| --- | --- | --- | --- |
| string / bool | String / bool | String / Boolean | 不把数字或文本自动转为布尔值 |
| uint / int | u64 / i64 | Long | uint 不接受负数。Kotlin 拒绝超过 Long 范围的整数，不截断 |
| number | f64 | Double | 有限数值 |
| object | serde_json::Map | JSONObject | 键名动态的对象 |
| json | Value | Any | 任意 JSON 值。字段必须存在，允许显式 null |
| T? | Option<T> | T? | 省略或 null 表示无值，非空时仍检查类型 |
| T[] | Vec<T> | List<T> | 逐项解析，可嵌套 |
| section | Section<T> | Section<T> | dashboard.runtime 里分别表示 Data 或 Error |

模型字段采用 Rust 蛇形或 Kotlin 小驼峰命名。原始 JSON 字段 tasks.list 分别映射为 tasks_list 与 tasksList。字段 type 在 Rust 中是 r#type。存储值显式 null 对应 Value::Null 或 JSONObject.NULL。动态设置值、事件载荷、任务结果与扩展清单可能包含任意结构，请按各自数据约定处理。

只解析当前模型中声明的字段，额外字段被忽略。类型校验不替代组件的内容校验。需要将快照、备份、治理基线等完整对象传回 CLI 时，请保存并复用原 JSON，避免丢失未知字段。服务端声明和 SDK 随包类型之间没有运行时协商。旧版 CLI 缺少必填字段时可直接使用原有 JSON 入口。

## 失败处理

成功信封含 apiVersion 为 1、ok 为 true 和 data，不能同时含 error。失败信封含 apiVersion 为 1、ok 为 false 和 error，不能同时含 data。error.code 是非空白字符串，error.message 是字符串。普通 SDK 继续透传未知的合法错误码。无效信封或类型化字段不匹配返回 invalid_api_response。各平台沿用各自 JSON 解析器，Kotlin 管理命令仍要求 data 是对象。

dashboard.runtime 每个分区独立返回 data 或 error。单项报告读取失败时可继续使用其他分区。若分区同时包含 data 与 error、缺失两者，或其已声明的字段类型错误，整个类型化解析失败。

Kotlin SDK 将启动失败、进程异常、等待超时、输出超限分别归入 api_unavailable、api_call_failed、api_timeout、response_too_large。线程中断继续交给调用方处理。Rust 进程接口不新增超时或大小限制。错误枚举只列常见错误，不能作为重试依据。执行写操作后若读取或解析响应失败，先重新核对当前状态，避免重复提交。
