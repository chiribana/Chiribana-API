# 治理命令速查

由 scripts/generate-governance.py 根据 spec/commands.json 生成。以下命令要求 root。治理命令只检查声明，不执行提供方。

| CLI | Rust | Kotlin | 用途 |
| --- | --- | --- | --- |
| permissions.audit | permissions_audit | permissionsAudit | 列出声明的权限、授权范围和兼容性警告 |
| permissions.check caller capability method | permissions_check | permissionsCheck | 按真实路由检查调用方能否使用此方法 |
| versions.resolve capability method range | versions_resolve | versionsResolve | 在满足版本范围的可用提供者中按优先级选择 |
| dependencies.graph | dependencies_graph | dependenciesGraph | 查看必需与可选依赖、阻断原因和环路 |
| contracts.list | contracts_list | contractsList | 查看方法契约、废弃标记和覆盖数 |
| contracts.diff baseline | contracts_diff | contractsDiff | 比较历史治理报告与当前接口声明，标出兼容性风险 |
| contracts.check module capability method sample | contracts_check | contractsCheck | 离线验证参数和返回值，支持仅返回值契约 |
| governance.report | governance_report | governanceReport | 一次读取权限、依赖和契约报告 |
