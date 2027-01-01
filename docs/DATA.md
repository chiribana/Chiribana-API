# 存储、日志与设置备份

这些是 API v1 的 root 管理命令。storage、结构化日志和公共设置备份由 CLI 实现，不要求模块提供同名 provider。调用方传模块 ID，状态目录由 CHIRIBANA_STATE_DIR 指定，默认 /data/adb/chiribana。请使用可信目录。模块之间按名称分区，具有 root 权限的进程仍可访问其他模块的数据。不要写入凭据、密钥或敏感业务数据。

## 模块存储

```sh
chiribana-api storage.info demo
chiribana-api storage.put demo ui.page '"overview"' 0
chiribana-api storage.get demo ui.page
chiribana-api storage.remove demo ui.page 1
```

- info 列出键名、revision、usedBytes、quotaBytes、maxKeys 和 maxValueBytes。usedBytes 计算紧凑 JSON 对象的字节数，空对象为 2。单模块最多 128 个键、256 KiB，单值最多 32 KiB，值嵌套深度上限 32。
- 模块必须在注册表中有效。键以 ASCII 字母或数字开头，后续可用字母、数字、点、下划线和短划线，总长 1 到 64。键仅用于 JSON 索引。读取不存在的键返回 storage_key_missing。
- put 接受一个 JSON 值，null 是有效值。remove 删除键。两者最后一个参数均为可选的期望修订号。版本不符返回 storage_conflict，超过配额返回 storage_quota。第一次写入前修订号为 0。重复写入相同值或删除缺失键不会增加修订号。
- 写操作串行完成读、检查、同目录临时文件落盘和原子替换。状态文件损坏时返回 state_invalid，不自动覆盖。Unix 下新建文件权限 0600，打开状态文件时拒绝跟随末端符号链接。

## 日志

```sh
chiribana-api logs.append demo warn 'queue delayed' '{"elapsedMs":120}'
chiribana-api logs.query demo info 0 50
chiribana-api logs.export demo warn 0 256
chiribana-api logs.tail demo 80
```

append 的消息不能为空，最长 2048 字节。最后一个参数是可选的 JSON 对象，最多 4096 字节，嵌套深度上限 32。API 添加单调递增的 seq 和 Unix 毫秒时间 timeMs。每个模块只保留最新 256 条，记录数组最多 256 KiB，达到任一上限会淘汰最早记录。rotated 是本次淘汰条数。

query 与 export 的可选参数依次为最低级别、排除的起始序号、最多返回条数，默认 debug、0、100。级别从低到高为 debug、info、warn、error、fatal。数量范围 1 到 256。按序号升序返回。继续读取时传回 cursor，more 表示还有匹配记录。gap 表示光标与最早保留记录间有缺口。query 返回 entries，export 返回 jsonl 字符串，嵌入的换行在单条 JSON 内转义。

原有 logs.read 和 logs.clear 仍由模块处理。tail [limit] 从 logs.read 的 data.value 或文本结果提取末尾若干行，默认 80 行，不复制到结构化日志库。模块使用 text_log 或 textLog 可按 UTF-8 字节安全截取最后 32 KiB，并返回原始大小、行数和截断标记。模块日志的清理不影响 API 的结构化日志。

### 跨模块搜索

~~~sh
chiribana-api logs.search '{"modules":["demo","sample"],"minimum":"warn","contains":"queue","limit":50}'
chiribana-api logs.search '{"modules":["demo","sample"],"minimum":"warn","contains":"queue","limit":50,"cursors":{"demo":12,"sample":3}}'
~~~

调用方需有 root 权限。Rust SDK 使用 log_search，Kotlin SDK 使用 searchLogs，参数都是一个 JSON 对象。只读本地结构化日志，不调用提供方，不读取 logcat。旧版 CLI 可能返回 method_not_found。

- modules 必填，指定 1 至 16 个不同的有效模块。没有日志的模块返回空结果。任何模块未知、无效或状态损坏都会使请求整体失败。
- minimum、limit 与单模块查询相同。contains 在消息正文中区分大小写地查找字面文本，最多 256 字节，默认不过滤。整个请求最多 16 KiB。
- entries 中每条记录带 module。数组同时受 limit 和 256 KiB 限制。各模块内部按序号推进，每次从各来源的下一条候选中取时间最早者，同一毫秒按模块 ID 排序。系统时钟回拨时仍保留各来源的序号顺序。各来源独立读取，不保证同一时刻的全局快照。
- more 为真时原样带回返回的 cursors 继续读取。每个模块各用一个排他序号，默认 0。已扫描完的来源推进到日志末尾，即使没有匹配项。不能传入请求以外的模块游标。改变过滤条件且想回看历史时应清空游标。
- gaps 列出因日志轮转而缺少历史的来源。以 module 和 seq 共同识别记录。请勿在检索条件中放入秘密，命令行参数可能被系统进程工具读取。

## 设置备份

```text
backup.create  <module> [字段名...]
backup.verify  <module> <归档 JSON>
backup.preview <module> <归档 JSON> [字段名...]
backup.apply   <module> <归档 JSON> <预览返回的 snapshot JSON> [字段名...]
```

1. create 只导出 settings.transactionKeys 中的字段，省略字段名会选中全部。保存返回的 data 对象，不要保存整层 CLI 回执。设置快照的数量及大小限制见[管理组件](CENTERS.md)。
2. verify 校验格式、模块 ID、版本和原始 body 字符串的 SHA-256。当前格式为 chiribana.settings.v1，外层仅含 body 和 sha256，归档输入最多 96 KiB。SHA-256 用于发现意外损坏，不能认证来源。归档未加密，须自行妥善保管。
3. preview 按归档中的字段名选择，迁移到当前 schema，再校验字段范围及当前可回滚列表。返回 changes 和 snapshot，不执行配置写入。应向用户展示前后值。旧版字段更名示例见[管理组件](CENTERS.md)。
4. apply 传入相同的归档文本、预览快照和选择。更换内容或选择需要重新预览。修订号或选中字段的当前值变化时会拒绝覆盖。写入使用单模块补偿事务，可用 config.history 和 config.rollback 撤销。手动提交的模块还需 config.apply。

原有 backup.export 与 backup.restore 使用各模块自有的格式。后者也会取得配置写锁，有未恢复的配置事务时会拒绝操作。直接 provider.call 或模块应用内的写入仍不受该锁管理。原始备份不可传给公共设置恢复命令。

## SDK 与一次性进程

| 功能 | Rust | Kotlin |
| --- | --- | --- |
| 存储 | storage_info、storage_get、storage_put、storage_remove | storageInfo、storageGet、storagePut、storageRemove |
| 日志 | log_append、log_query、text_log | appendLog、queryLogs、textLog |
| 备份 | backup_create、backup_verify、backup_preview、backup_apply | createBackup、verifyBackup、previewBackup、applyBackup |

Kotlin 的 ChiribanaNative.finishProvider 仅用于独立 app_process 入口的最后一步。写出一份 v1 JSON、刷新标准输出、检查写入状态并结束进程。不要在应用或常驻服务进程内调用。调用方仍需同时验证进程状态和协议结果。
