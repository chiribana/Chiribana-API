# 公共管理命令速查

由 scripts/generate-governance.py 根据 spec/commands.json 生成。以下命令要求 root。此表仅覆盖已迁入注册表的命令。部分命令会修改状态或调用提供方。方括号表示可选参数，省略号表示可重复的字符串。默认值对应 CLI 与 Kotlin，Rust 需显式传入默认值。参数类型与兼容策略见[命令注册](COMMANDS.md)。

| CLI | Rust | Kotlin | 用途 |
| --- | --- | --- | --- |
| permissions.audit | permissions_audit | permissionsAudit | 列出声明的权限、授权范围和兼容性警告 |
| permissions.check caller:text capability:text method:text | permissions_check | permissionsCheck | 按真实路由检查调用方能否使用此方法 |
| versions.resolve capability:text method:text range:text | versions_resolve | versionsResolve | 在满足版本范围的可用提供者中按优先级选择 |
| dependencies.graph | dependencies_graph | dependenciesGraph | 查看必需与可选依赖、阻断原因和环路 |
| contracts.list | contracts_list | contractsList | 查看方法契约、废弃标记和覆盖数 |
| contracts.diff baseline:document | contracts_diff | contractsDiff | 比较历史治理报告与当前接口声明，标出兼容性风险 |
| contracts.check module:text capability:text method:text sample:document | contracts_check | contractsCheck | 离线验证参数和返回值，支持仅返回值契约 |
| governance.report | governance_report | governanceReport | 一次读取权限、依赖和契约报告 |
| commands.list | commands_list | commandsList | 列出已迁入注册表的管理命令、参数与 SDK 名称 |
| storage.info module:text | storage_info | storageInfo | 查看模块存储配额与修订号 |
| storage.get module:text key:raw | storage_get | storageGet | 读取指定键的值 |
| storage.put module:text key:raw value:value [revision:u64] | storage_put | storagePut | 写入任意 JSON 值，可按修订号检查冲突 |
| storage.remove module:text key:raw [revision:u64] | storage_remove | storageRemove | 删除指定键，可按修订号检查冲突 |
| logs.append module:text level:raw message:raw [fields:object={}] | log_append | appendLog | 追加结构化日志 |
| logs.query module:text [minimum:raw="debug"] [since:u64=0] [limit:size=100] | log_query | queryLogs | 按级别与游标读取结构化日志 |
| logs.export module:text [minimum:raw="debug"] [since:u64=0] [limit:size=100] | log_export | exportLogs | 按级别与游标导出 JSONL |
| logs.search filter:document | log_search | searchLogs | 检索多个模块的本地结构化日志 |
| logs.tail module:text [limit:size=80] | log_tail | tailLogs | 读取模块日志末尾的若干行 |
| backup.create module:text [keys:rest...] | backup_create | createBackup | 按字段创建公共设置备份 |
| backup.verify module:text archive:document | backup_verify | verifyBackup | 校验备份摘要及所属模块 |
| backup.preview module:text archive:document [keys:rest...] | backup_preview | previewBackup | 预览设置恢复结果 |
| backup.apply module:text archive:document snapshot:object [keys:rest...] | backup_apply | applyBackup | 按预览快照恢复选定字段 |
| dashboard.snapshot | dashboard_snapshot | dashboardSnapshot | 聚合读取模块、分组和系统摘要 |
| dashboard.runtime | dashboard_runtime | dashboardRuntime | 聚合读取运行页数据，按分区保留错误 |
| diagnostics.summary | diagnostics | diagnostics | 查看本地诊断摘要 |
| services.plan [module:raw] | service_plan | servicePlan | 查看全部或指定模块的服务依赖计划 |
| metrics.summary | metrics_summary | metricsSummary | 查看调用统计 |
| metrics.trend | metrics_trend | metricsTrend | 按时间段查看调用趋势 |
| metrics.enable | metrics_enable | metricsEnable | 启用调用统计 |
| metrics.disable | metrics_disable | metricsDisable | 停用调用统计 |
| metrics.clear | clear_metrics | clearMetrics | 清除统计样本 |
| scheduler.create spec:object | create_schedule | createSchedule | 创建诊断计划 |
| scheduler.list | schedules | schedules | 列出诊断计划 |
| scheduler.pause id:u64 | pause_schedule | pauseSchedule | 暂停计划 |
| scheduler.resume id:u64 | resume_schedule | resumeSchedule | 恢复计划 |
| scheduler.remove id:u64 | remove_schedule | removeSchedule | 删除计划 |
| scheduler.tick | tick_schedules | tickSchedules | 检查到期计划 |
| scheduler.run seconds:u64 | run_schedules | runSchedules | 前台检查计划 1 至 300 秒 |
| config.snapshot module:text | config_snapshot | configSnapshot | 读取可回滚设置的快照 |
| config.commit module:text snapshot:object changes:object | commit_config | commitConfig | 核对快照后提交设置变更 |
| config.validate module:text changes:object | validate_config | validateConfig | 按设置声明检查变更（兼容旧调用，忽略末尾多余参数） |
| config.transaction module:text changes:object [revision:u64] | config_transaction | configTransaction | 提交设置事务，可指定预期修订号 |
| config.migrate module:text version:u32 changes:object | migrate_config | migrateConfig | 从指定版本预览设置迁移（兼容旧调用，忽略末尾多余参数） |
| config.history module:text | config_history | configHistory | 查看修订记录与变更键名（兼容旧调用，忽略末尾多余参数） |
| config.rollback module:text revision:u64 | rollback_config | rollbackConfig | 回滚最近一次尚未撤销的修订 |
| tasks.start module:raw capability:raw method:raw | start_task | startTask | 提交异步任务 |
| tasks.list | list_tasks | listTasks | 列出任务概要，省略结果（兼容旧调用，忽略末尾多余参数） |
| tasks.get id:u64 | task | task | 查看任务详情（兼容旧调用，忽略末尾多余参数） |
| tasks.cancel id:u64 | cancel_task | cancelTask | 请求取消任务（兼容旧调用，忽略末尾多余参数） |
| events.queue [since:u64=0] [event:raw="*"] [status:raw] | event_queue | eventQueue | 按序号、事件和状态筛选队列，* 匹配所有事件（兼容旧调用，忽略末尾多余参数） |
| events.summary | event_summary | eventSummary | 查看事件状态统计（兼容旧调用，忽略末尾多余参数） |
| events.subscriptions | event_subscriptions | eventSubscriptions | 列出事件订阅与优先级（兼容旧调用，忽略末尾多余参数） |
| events.dead [event:raw] | dead_events | deadEvents | 按事件筛选死信（兼容旧调用，忽略末尾多余参数） |
| events.ack seq:u64 | acknowledge_event | acknowledgeEvent | 确认已投递事件（别名 events.confirm）（兼容旧调用，忽略末尾多余参数） |
| events.retry seq:u64 | retry_event | retryEvent | 将未确认事件重新排队（兼容旧调用，忽略末尾多余参数） |
| events.retryDead seq:u64 | retry_dead_event | retryDeadEvent | 将死信重新排队（兼容旧调用，忽略末尾多余参数） |
| modules.list | list_modules | listModules | 列出模块清单和安装数量（兼容旧调用，忽略末尾多余参数） |
| modules.get module:raw | get_module | getModule | 读取单个模块的声明和校验结果（兼容旧调用，忽略末尾多余参数） |
| groups.list | list_groups | listGroups | 列出分组定义和成员（兼容旧调用，忽略末尾多余参数） |
| groups.get group:raw | get_group | getGroup | 读取分组定义和成员（兼容旧调用，忽略末尾多余参数） |
| services.list | list_services | listServices | 列出服务声明，不执行探测（兼容旧调用，忽略末尾多余参数） |
| services.get module:text | get_service_info | getServiceInfo | 读取指定模块的服务声明，不执行探测 |
| providers.health [capability:raw] | provider_health | providerHealth | 按可选能力筛选提供方及入口可用性，不执行探测（兼容旧调用，忽略末尾多余参数） |
| events.page filter:document | event_page | eventPage | 按序号升序读取一页事件，可筛选名称和状态 |
| tasks.page filter:document | task_page | taskPage | 按编号降序读取一页已保存的任务概要，不触发任务恢复 |
| menu.get group:raw [page:raw] | get_menu | getMenu | 读取分组菜单或模块页面，部分页面会查询提供方（兼容旧调用，忽略末尾多余参数） |
| apps.list module:raw | list_apps | listApps | 读取模块提供的应用列表（兼容旧调用，忽略末尾多余参数） |
| apps.detail module:raw package_name:raw | app_detail | appDetail | 读取模块提供的应用详情（兼容旧调用，忽略末尾多余参数） |
| status.get module:raw | module_status | moduleStatus | 查询模块状态，返回提供方及原始数据（兼容旧调用，忽略末尾多余参数） |
| logs.read module:raw [extra:rest...] | read_logs | readLogs | 读取模块原生日志，保留附加参数 |
| backup.export module:raw [extra:rest...] | export_backup | exportBackup | 导出模块原生备份，保留附加参数 |
| update.check module:raw | check_update | checkUpdate | 查询模块更新信息（兼容旧调用，忽略末尾多余参数） |
| hooks.list | list_hooks | listHooks | 列出清单声明的扩展点，不调用提供方（兼容旧调用，忽略末尾多余参数） |

## 保留原分派的命令

下列名称仅用于核对分派范围。它们不加入 commands.list，不由此表生成 SDK。

| 分组 | 数量 | 命令 |
| --- | ---: | --- |
| 权限条件不同的基础查询 | 3 | system.info、capabilities.list、debug.group |
| 内部任务进程与进度上报 | 2 | tasks.worker、tasks.progress |
| 实时服务探测与生命周期操作 | 5 | services.health、services.start、services.stop、services.reload、services.restart |
| 沿用原有参数或返回约定的组件接口 | 8 | config.schema、config.values、config.set、config.apply、config.applied、config.restoreDefaults、logs.clear、backup.restore |
| 事件生产、轮询与分发 | 4 | events.poll、events.emit、events.dispatchAsync、events.dispatch |
| 动态路由、查询与调用 | 4 | providers.query、provider.call、capability.resolve、capability.call |
| 扩展点与外置运行时诊断 | 4 | hooks.invoke、zygisk.status、zygisk.list、zygisk.plan |
