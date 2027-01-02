# 管理命令返回类型与常见错误

由 spec/responses.json 和 spec/commands.json 自动生成。[使用说明](RESPONSES.md)

| CLI | Rust typed | Kotlin ChiribanaTyped | 返回类型 |
| --- | --- | --- | --- |
| permissions.audit | permissions_audit | permissionsAudit | [PermissionAudit](#permissionaudit) |
| permissions.check | permissions_check | permissionsCheck | [PermissionDecision](#permissiondecision) |
| versions.resolve | versions_resolve | versionsResolve | [PermissionDecision](#permissiondecision) |
| dependencies.graph | dependencies_graph | dependenciesGraph | [DependencyGraph](#dependencygraph) |
| contracts.list | contracts_list | contractsList | [ContractList](#contractlist) |
| contracts.diff | contracts_diff | contractsDiff | [ContractDiff](#contractdiff) |
| contracts.check | contracts_check | contractsCheck | [ContractCheck](#contractcheck) |
| governance.report | governance_report | governanceReport | [GovernanceReport](#governancereport) |
| commands.list | commands_list | commandsList | [CommandCatalog](#commandcatalog) |
| storage.info | storage_info | storageInfo | [StorageInfo](#storageinfo) |
| storage.get | storage_get | storageGet | [StorageValue](#storagevalue) |
| storage.put | storage_put | storagePut | [StorageChange](#storagechange) |
| storage.remove | storage_remove | storageRemove | [StorageChange](#storagechange) |
| logs.append | log_append | appendLog | [LogReceipt](#logreceipt) |
| logs.query | log_query | queryLogs | [LogPage](#logpage) |
| logs.export | log_export | exportLogs | [LogExport](#logexport) |
| logs.search | log_search | searchLogs | [LogSearch](#logsearch) |
| logs.tail | log_tail | tailLogs | [LogTail](#logtail) |
| backup.create | backup_create | createBackup | [BackupArchive](#backuparchive) |
| backup.verify | backup_verify | verifyBackup | [BackupCheck](#backupcheck) |
| backup.preview | backup_preview | previewBackup | [BackupPreview](#backuppreview) |
| backup.apply | backup_apply | applyBackup | [ConfigChange](#configchange) |
| dashboard.snapshot | dashboard_snapshot | dashboardSnapshot | [DashboardSnapshot](#dashboardsnapshot) |
| dashboard.runtime | dashboard_runtime | dashboardRuntime | [DashboardRuntime](#dashboardruntime) |
| diagnostics.summary | diagnostics | diagnostics | [Diagnostics](#diagnostics) |
| services.plan | service_plan | servicePlan | [ServicePlan](#serviceplan) |
| metrics.summary | metrics_summary | metricsSummary | [MetricsReport](#metricsreport) |
| metrics.trend | metrics_trend | metricsTrend | [MetricsReport](#metricsreport) |
| metrics.enable | metrics_enable | metricsEnable | [MetricsState](#metricsstate) |
| metrics.disable | metrics_disable | metricsDisable | [MetricsState](#metricsstate) |
| metrics.clear | clear_metrics | clearMetrics | [MetricsState](#metricsstate) |
| scheduler.create | create_schedule | createSchedule | [Schedule](#schedule) |
| scheduler.list | schedules | schedules | [ScheduleList](#schedulelist) |
| scheduler.pause | pause_schedule | pauseSchedule | [ScheduleAction](#scheduleaction) |
| scheduler.resume | resume_schedule | resumeSchedule | [ScheduleAction](#scheduleaction) |
| scheduler.remove | remove_schedule | removeSchedule | [ScheduleAction](#scheduleaction) |
| scheduler.tick | tick_schedules | tickSchedules | [ScheduleTick](#scheduletick) |
| scheduler.run | run_schedules | runSchedules | [ScheduleTick](#scheduletick) |
| config.snapshot | config_snapshot | configSnapshot | [ConfigSnapshot](#configsnapshot) |
| config.commit | commit_config | commitConfig | [ConfigChange](#configchange) |
| config.validate | validate_config | validateConfig | [ConfigCheck](#configcheck) |
| config.transaction | config_transaction | configTransaction | [ConfigChange](#configchange) |
| config.migrate | migrate_config | migrateConfig | [ConfigMigration](#configmigration) |
| config.history | config_history | configHistory | [ConfigHistory](#confighistory) |
| config.rollback | rollback_config | rollbackConfig | [ConfigRollback](#configrollback) |
| tasks.start | start_task | startTask | [TaskInfo](#taskinfo) |
| tasks.list | list_tasks | listTasks | [TaskList](#tasklist) |
| tasks.get | task | task | [TaskInfo](#taskinfo) |
| tasks.cancel | cancel_task | cancelTask | [TaskInfo](#taskinfo) |
| events.queue | event_queue | eventQueue | [EventQueue](#eventqueue) |
| events.summary | event_summary | eventSummary | [EventSummary](#eventsummary) |
| events.subscriptions | event_subscriptions | eventSubscriptions | [Subscriptions](#subscriptions) |
| events.dead | dead_events | deadEvents | [EventQueue](#eventqueue) |
| events.ack | acknowledge_event | acknowledgeEvent | [EventRecord](#eventrecord) |
| events.retry | retry_event | retryEvent | [EventRecord](#eventrecord) |
| events.retryDead | retry_dead_event | retryDeadEvent | [EventRecord](#eventrecord) |
| modules.list | list_modules | listModules | [ModuleList](#modulelist) |
| modules.get | get_module | getModule | [ModuleInfo](#moduleinfo) |
| groups.list | list_groups | listGroups | [GroupList](#grouplist) |
| groups.get | get_group | getGroup | [GroupInfo](#groupinfo) |
| services.list | list_services | listServices | [ServiceList](#servicelist) |
| services.get | get_service_info | getServiceInfo | [ServiceInfo](#serviceinfo) |
| providers.health | provider_health | providerHealth | [ProviderHealth](#providerhealth) |
| events.page | event_page | eventPage | [EventPage](#eventpage) |
| tasks.page | task_page | taskPage | [TaskPage](#taskpage) |
| menu.get | get_menu | getMenu | [MenuPage](#menupage) |
| apps.list | list_apps | listApps | [ProviderReply](#providerreply) |
| apps.detail | app_detail | appDetail | [ProviderReply](#providerreply) |
| status.get | module_status | moduleStatus | [ProviderReply](#providerreply) |
| logs.read | read_logs | readLogs | [ProviderReply](#providerreply) |
| backup.export | export_backup | exportBackup | [ProviderReply](#providerreply) |
| update.check | check_update | checkUpdate | [ProviderReply](#providerreply) |
| hooks.list | list_hooks | listHooks | [HookList](#hooklist) |

## 常见错误

| code | 含义 |
| --- | --- |
| api_unavailable | 无法启动 API 进程 |
| api_call_failed | API 进程或输出读取失败 |
| api_timeout | 等待 API 或输出超时 |
| response_too_large | 响应超过客户端上限 |
| invalid_api_response | 响应信封或返回字段无效 |
| permission_denied | 没有调用权限 |
| invalid_arguments | 参数错误 |
| method_not_found | 命令不存在 |
| module_not_found | 模块不存在 |
| module_invalid | 模块声明无效 |
| capability_denied | 调用超出声明范围 |
| capability_unavailable | 能力不可用 |
| version_mismatch | 版本要求不匹配 |
| invalid_baseline | 基线无效 |
| contract_arguments | 参数不符合契约 |
| contract_result | 结果不符合契约 |
| invalid_config | 配置无效 |
| config_conflict | 修订号或快照冲突 |
| config_busy | 配置正在使用 |
| recovery_required | 配置需要恢复 |
| transaction_reverted | 事务失败且已回滚 |
| transaction_not_allowed | 字段不支持事务 |
| backup_preview_changed | 恢复预览已失效 |
| storage_key_missing | 键不存在 |
| invalid_storage_key | 键名无效 |
| storage_conflict | 存储修订号冲突 |
| storage_quota | 存储超过限额 |
| invalid_log_level | 日志等级无效 |
| invalid_log | 日志格式无效 |
| task_not_allowed | 任务未声明 |
| task_not_found | 找不到任务 |
| task_finished | 任务已结束 |
| task_limit | 已达到任务上限 |
| schedule_not_found | 计划不存在 |
| schedule_limit | 已达到计划上限 |
| schedule_not_allowed | 不支持该调度请求 |
| scheduler_busy | 调度器忙 |
| event_not_found | 找不到事件 |
| event_not_dead | 事件已离开死信队列 |
| event_confirmed | 事件已确认 |
| event_not_delivered | 事件尚未投递 |
| event_store_invalid | 事件存储无效 |
| provider_timeout | 提供方响应超时 |
| state_invalid | 状态文件无效 |

## 字段

字段名沿用原始 JSON。问号表示可缺失或为 null，方括号表示数组。section 表示单项成功或失败。

### ProviderReply

~~~text
capability  string
method  string
provider  string
data  json
~~~

### MenuPage

~~~text
group  string
page  string
sections  object[]
~~~

### HookInfo

~~~text
module  string
point  string
capability  string
method  string
priority  int
~~~

### HookList

~~~text
hooks  HookInfo[]
~~~

### CommandArgument

~~~text
name  string
type  string
optional  bool?
default  json?
kotlin  string?
nonempty  bool?
~~~

### CommandInfo

~~~text
command  string
args  CommandArgument[]
rust  string
kotlin  string
description  string
timeout  uint?
aliases  string[]?
legacyExtra  bool?
~~~

### CommandCatalog

~~~text
scope  string
requiresRoot  bool
count  uint
commands  CommandInfo[]
~~~

### Issue

~~~text
code  string
module  string?
capability  string?
requiredBy  string?
component  string?
path  string[]?
count  uint?
~~~

### PermissionModule

~~~text
module  string
valid  bool
strict  bool
imports  object?
providers  object
legacyCapabilities  string[]
optional  string[]
~~~

### PermissionAudit

~~~text
modules  PermissionModule[]
warnings  Issue[]
scope  string
authenticated  bool
~~~

### PermissionDecision

~~~text
allowed  bool
code  string?
provider  string?
version  string?
normalized  string?
deprecated  bool?
~~~

### DependencyEdge

~~~text
module  string
capability  string
optional  bool
requirement  json?
candidates  string[]
satisfiedBy  string?
issue  string?
~~~

### BlockedModule

~~~text
module  string
errors  string[]
~~~

### DependencyGraph

~~~text
valid  bool
order  string[]
blocked  BlockedModule[]
cycles  string[][]
edges  DependencyEdge[]
~~~

### ContractEntry

~~~text
module  string
capability  string
method  string
version  string?
contract  object
~~~

### ContractCoverage

~~~text
module  string
declaredMethods  uint
covered  uint
unversionedProviders  uint
~~~

### ContractList

~~~text
declaredMethods  uint
covered  uint
resultOnly  uint?
contracts  ContractEntry[]
modules  ContractCoverage[]?
~~~

### ContractChange

~~~text
module  string
capability  string?
method  string?
severity  string
code  string
beforeVersion  string?
afterVersion  string?
majorIncreased  bool?
~~~

### ContractDiff

~~~text
breaking  uint
review  uint
compatible  uint
withoutMajorIncrease  uint
unknownBaselineVersions  uint
changes  ContractChange[]
~~~

### ContractCheck

~~~text
valid  bool
checkedArguments  bool
checkedResult  bool
deprecated  bool
~~~

### GovernanceReport

~~~text
permissions  PermissionAudit
dependencies  DependencyGraph
contracts  ContractList
~~~

### StorageInfo

~~~text
module  string
revision  uint
usedBytes  uint
quotaBytes  uint
maxKeys  uint
maxValueBytes  uint
keys  string[]
~~~

### StorageValue

~~~text
module  string
revision  uint
key  string
value  json
~~~

### StorageChange

~~~text
module  string
revision  uint
changed  bool
usedBytes  uint
~~~

### LogReceipt

~~~text
seq  uint
rotated  uint
~~~

### LogRecord

~~~text
seq  uint
timeMs  uint
level  string
message  string
fields  object
module  string?
~~~

### LogPage

~~~text
module  string
oldest  uint?
cursor  uint
more  bool
gap  bool
entries  LogRecord[]
~~~

### LogExport

~~~text
module  string
oldest  uint?
cursor  uint
more  bool
gap  bool
jsonl  string
~~~

### LogSearch

~~~text
entries  LogRecord[]
cursors  object
gaps  string[]
more  bool
~~~

### LogTail

~~~text
module  string
lines  string[]
truncated  bool
~~~

### BackupArchive

~~~text
sha256  string
body  string
~~~

### BackupCheck

~~~text
module  string
schemaVersion  uint
createdMs  uint
keys  string[]
valid  bool
~~~

### FieldChange

~~~text
key  string
before  json
after  json
~~~

### BackupPreview

~~~text
snapshot  ConfigSnapshot
changes  FieldChange[]
~~~

### ConfigSnapshot

~~~text
module  string
schemaVersion  uint
revision  uint
values  object
restoreDigest  string?
~~~

### ConfigChange

~~~text
revision  uint
changed  bool
commit  string?
~~~

### ConfigCheck

~~~text
valid  bool
schemaVersion  uint
~~~

### ConfigMigration

~~~text
schemaVersion  uint
values  object
~~~

### ConfigRevision

~~~text
revision  uint
stage  string
schemaVersion  uint
keys  string[]
~~~

### ConfigHistory

~~~text
revision  uint
history  ConfigRevision[]
~~~

### ConfigRollback

~~~text
revision  uint
reverted  uint
~~~

### TaskJob

~~~text
kind  string
module  string?
capability  string?
method  string?
event  string?
~~~

### TaskInfo

~~~text
id  uint
job  TaskJob
state  string
progress  uint
createdMs  uint
updatedMs  uint
result  json?
error  string?
~~~

### TaskList

~~~text
tasks  TaskInfo[]
~~~

### TaskPage

~~~text
tasks  TaskInfo[]
cursor  uint
more  bool
gap  bool
~~~

### TaskCounts

~~~text
total  uint
active  uint
failed  uint
~~~

### EventCounts

~~~text
pending  uint
delivered  uint
confirmed  uint
dead  uint
~~~

### EventRef

~~~text
seq  uint
event  string
attempts  uint?
~~~

### EventSummary

~~~text
counts  EventCounts
dead  EventRef[]
delivered  EventRef[]
~~~

### EventRecord

~~~text
seq  uint
event  string
source  string
payload  json
delivered  bool
deliveries  json[]
idempotency_key  string?
attempts  uint
confirmed  bool
deadLetter  bool
~~~

### EventQueue

~~~text
events  EventRecord[]
~~~

### EventPage

~~~text
events  EventRecord[]
cursor  uint
more  bool
gap  bool
~~~

### Subscription

~~~text
module  string
event  string
priority  int
filter  object?
~~~

### Subscriptions

~~~text
subscriptions  Subscription[]
~~~

### MetricGroup

~~~text
operation  string
minuteMs  uint?
calls  uint
failures  uint
timeouts  uint
successRate  number
meanUs  uint
p50Us  uint
p95Us  uint
p99Us  uint
~~~

### MetricsReport

~~~text
enabled  bool
capacity  uint
samples  uint
groups  MetricGroup[]
~~~

### MetricsState

~~~text
enabled  bool
~~~

### ScheduleSpec

~~~text
module  string
capability  string
method  string
delaySec  uint
everySec  uint?
afterTask  uint?
retries  uint
~~~

### Schedule

~~~text
id  uint
spec  ScheduleSpec
paused  bool
nextMs  uint?
taskId  uint?
waiting  bool
retriesUsed  uint
last  string
~~~

### ScheduleList

~~~text
plans  Schedule[]
~~~

### ScheduleAction

~~~text
schedule  uint
action  string
~~~

### StartedTask

~~~text
schedule  uint
task  uint
~~~

### ScheduleTick

~~~text
started  StartedTask[]
plans  Schedule[]
~~~

### ServicePlan

~~~text
valid  bool
target  string?
order  string[]
blocked  string[]
issues  Issue[]
~~~

### ServiceInfo

~~~text
module  string
name  string
valid  bool
probe  object?
actions  string[]
version  string
dependsOn  string[]
~~~

### ServiceList

~~~text
services  ServiceInfo[]
~~~

### Diagnostics

~~~text
modules  uint
providers  uint
servicePlan  ServicePlan
tasks  TaskCounts?
events  EventCounts?
conflictCount  uint
issues  Issue[]
~~~

### SystemInfo

~~~text
name  string
version  string
versionCode  uint
apiVersion  uint
root  bool
~~~

### ModuleInfo

~~~text
id  string
name  string
directory  string
author  string
description  string
enabled  bool
hasWebUi  bool
pendingUpdate  bool
apiVersion  uint
version  string
versionCode  uint
groups  string[]
requires  string[]
optionalRequires  string[]
conflicts  string[]
provides  object
valid  bool
errors  string[]
warnings  string[]
effectiveCapabilities  string[]
optionalCapabilities  string[]
~~~

### GroupInfo

~~~text
id  string
title  string
description  string
order  int
capabilities  string[]
members  string[]
~~~

### ProviderInfo

~~~text
module  string
capability  string
available  bool
moduleOnly  bool
queries  string[]
tasks  string[]
transport  string
entry  string
classpath  string?
class  string?
binderService  string?
priority  int
version  string
methods  string[]
~~~

### ProviderHealth

~~~text
providers  ProviderInfo[]
count  uint
~~~

### ModuleList

~~~text
modules  object[]
installedCount  uint
~~~

### GroupList

~~~text
groups  object[]
~~~

### DashboardSnapshot

~~~text
modules.list  ModuleList
groups.list  GroupList
system.info  SystemInfo
zygisk.status  object
zygisk.plan  object
~~~

### DashboardRuntime

~~~text
diagnostics.summary  section<Diagnostics>
services.list  section<ServiceList>
tasks.list  section<TaskList>
events.summary  section<EventSummary>
metrics.summary  section<MetricsReport>
scheduler.list  section<ScheduleList>
~~~
