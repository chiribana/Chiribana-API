package org.chiribana.api.native

import org.json.JSONArray
import org.json.JSONObject

/** Typed projections of management responses. Unknown fields are ignored. */
object ChiribanaTyped {
    sealed class Section<out T> {
        data class Data<T>(val data: T) : Section<T>()
        data class Error(val failure: ChiribanaNative.ApiFailure) : Section<Nothing>()
    }

    private fun invalid(): Nothing =
        throw ChiribanaNative.ApiFailure("invalid_api_response", "Invalid management response")

    private fun obj(value: Any?): JSONObject = value as? JSONObject ?: invalid()
    private fun text(value: Any?): String = value as? String ?: invalid()
    private fun flag(value: Any?): Boolean = value as? Boolean ?: invalid()
    private fun integer(value: Any?): Long = when (value) {
        is Int -> value.toLong()
        is Long -> value
        else -> invalid()
    }
    private fun unsigned(value: Any?): Long = integer(value).takeIf { it >= 0 } ?: invalid()
    private fun number(value: Any?): Double =
        (value as? Number)?.toDouble()?.takeIf { it.isFinite() } ?: invalid()
    private fun jsonValue(value: Any?): Any = value ?: invalid()

    private fun <T> optional(value: Any?, decode: (Any) -> T): T? =
        if (value == null || value === JSONObject.NULL) null else decode(value)

    private fun <T> items(value: Any?, decode: (Any?) -> T): List<T> {
        val array = value as? JSONArray ?: invalid()
        return List(array.length()) { decode(array.opt(it)) }
    }

    private fun <T> section(value: Any?, decode: (JSONObject) -> T): Section<T> {
        val row = obj(value)
        if (row.has("data") == row.has("error")) invalid()
        return if (row.has("data")) Section.Data(decode(obj(row.opt("data"))))
        else Section.Error(ChiribanaNative.decodeError(obj(row.opt("error"))))
    }

    // BEGIN GENERATED COMMANDS
    enum class ErrorCode(val code: String) {
        API_UNAVAILABLE("api_unavailable"),
        API_CALL_FAILED("api_call_failed"),
        API_TIMEOUT("api_timeout"),
        RESPONSE_TOO_LARGE("response_too_large"),
        INVALID_API_RESPONSE("invalid_api_response"),
        PERMISSION_DENIED("permission_denied"),
        INVALID_ARGUMENTS("invalid_arguments"),
        METHOD_NOT_FOUND("method_not_found"),
        MODULE_NOT_FOUND("module_not_found"),
        MODULE_INVALID("module_invalid"),
        CAPABILITY_DENIED("capability_denied"),
        CAPABILITY_UNAVAILABLE("capability_unavailable"),
        VERSION_MISMATCH("version_mismatch"),
        INVALID_BASELINE("invalid_baseline"),
        CONTRACT_ARGUMENTS("contract_arguments"),
        CONTRACT_RESULT("contract_result"),
        INVALID_CONFIG("invalid_config"),
        CONFIG_CONFLICT("config_conflict"),
        CONFIG_BUSY("config_busy"),
        RECOVERY_REQUIRED("recovery_required"),
        TRANSACTION_REVERTED("transaction_reverted"),
        TRANSACTION_NOT_ALLOWED("transaction_not_allowed"),
        BACKUP_PREVIEW_CHANGED("backup_preview_changed"),
        STORAGE_KEY_MISSING("storage_key_missing"),
        INVALID_STORAGE_KEY("invalid_storage_key"),
        STORAGE_CONFLICT("storage_conflict"),
        STORAGE_QUOTA("storage_quota"),
        INVALID_LOG_LEVEL("invalid_log_level"),
        INVALID_LOG("invalid_log"),
        TASK_NOT_ALLOWED("task_not_allowed"),
        TASK_NOT_FOUND("task_not_found"),
        TASK_FINISHED("task_finished"),
        TASK_LIMIT("task_limit"),
        SCHEDULE_NOT_FOUND("schedule_not_found"),
        SCHEDULE_LIMIT("schedule_limit"),
        SCHEDULE_NOT_ALLOWED("schedule_not_allowed"),
        SCHEDULER_BUSY("scheduler_busy"),
        EVENT_NOT_FOUND("event_not_found"),
        EVENT_NOT_DEAD("event_not_dead"),
        EVENT_CONFIRMED("event_confirmed"),
        EVENT_NOT_DELIVERED("event_not_delivered"),
        EVENT_STORE_INVALID("event_store_invalid"),
        PROVIDER_TIMEOUT("provider_timeout"),
        STATE_INVALID("state_invalid"),
    }

    @JvmStatic
    fun errorCode(code: String): ErrorCode? = ErrorCode.values().firstOrNull { it.code == code }

    data class ProviderReply(
        val capability: String,
        val method: String,
        val provider: String,
        val data: Any,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ProviderReply = ProviderReply(
                capability = text(row.opt("capability")),
                method = text(row.opt("method")),
                provider = text(row.opt("provider")),
                data = jsonValue(row.opt("data")),
            )
        }
    }

    data class MenuPage(
        val group: String,
        val page: String,
        val sections: List<JSONObject>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): MenuPage = MenuPage(
                group = text(row.opt("group")),
                page = text(row.opt("page")),
                sections = items(row.opt("sections")) { v0 -> obj(v0) },
            )
        }
    }

    data class HookInfo(
        val module: String,
        val point: String,
        val capability: String,
        val method: String,
        val priority: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): HookInfo = HookInfo(
                module = text(row.opt("module")),
                point = text(row.opt("point")),
                capability = text(row.opt("capability")),
                method = text(row.opt("method")),
                priority = integer(row.opt("priority")),
            )
        }
    }

    data class HookList(
        val hooks: List<HookInfo>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): HookList = HookList(
                hooks = items(row.opt("hooks")) { v0 -> HookInfo.fromJson(obj(v0)) },
            )
        }
    }

    data class CommandArgument(
        val name: String,
        val type: String,
        val optional: Boolean?,
        val default: Any?,
        val kotlin: String?,
        val nonempty: Boolean?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): CommandArgument = CommandArgument(
                name = text(row.opt("name")),
                type = text(row.opt("type")),
                optional = optional(row.opt("optional")) { v0 -> flag(v0) },
                default = optional(row.opt("default")) { v0 -> jsonValue(v0) },
                kotlin = optional(row.opt("kotlin")) { v0 -> text(v0) },
                nonempty = optional(row.opt("nonempty")) { v0 -> flag(v0) },
            )
        }
    }

    data class CommandInfo(
        val command: String,
        val args: List<CommandArgument>,
        val rust: String,
        val kotlin: String,
        val description: String,
        val timeout: Long?,
        val aliases: List<String>?,
        val legacyExtra: Boolean?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): CommandInfo = CommandInfo(
                command = text(row.opt("command")),
                args = items(row.opt("args")) { v0 -> CommandArgument.fromJson(obj(v0)) },
                rust = text(row.opt("rust")),
                kotlin = text(row.opt("kotlin")),
                description = text(row.opt("description")),
                timeout = optional(row.opt("timeout")) { v0 -> unsigned(v0) },
                aliases = optional(row.opt("aliases")) { v0 -> items(v0) { v1 -> text(v1) } },
                legacyExtra = optional(row.opt("legacyExtra")) { v0 -> flag(v0) },
            )
        }
    }

    data class CommandCatalog(
        val scope: String,
        val requiresRoot: Boolean,
        val count: Long,
        val commands: List<CommandInfo>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): CommandCatalog = CommandCatalog(
                scope = text(row.opt("scope")),
                requiresRoot = flag(row.opt("requiresRoot")),
                count = unsigned(row.opt("count")),
                commands = items(row.opt("commands")) { v0 -> CommandInfo.fromJson(obj(v0)) },
            )
        }
    }

    data class Issue(
        val code: String,
        val module: String?,
        val capability: String?,
        val requiredBy: String?,
        val component: String?,
        val path: List<String>?,
        val count: Long?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): Issue = Issue(
                code = text(row.opt("code")),
                module = optional(row.opt("module")) { v0 -> text(v0) },
                capability = optional(row.opt("capability")) { v0 -> text(v0) },
                requiredBy = optional(row.opt("requiredBy")) { v0 -> text(v0) },
                component = optional(row.opt("component")) { v0 -> text(v0) },
                path = optional(row.opt("path")) { v0 -> items(v0) { v1 -> text(v1) } },
                count = optional(row.opt("count")) { v0 -> unsigned(v0) },
            )
        }
    }

    data class PermissionModule(
        val module: String,
        val valid: Boolean,
        val strict: Boolean,
        val imports: JSONObject?,
        val providers: JSONObject,
        val legacyCapabilities: List<String>,
        val optional: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): PermissionModule = PermissionModule(
                module = text(row.opt("module")),
                valid = flag(row.opt("valid")),
                strict = flag(row.opt("strict")),
                imports = optional(row.opt("imports")) { v0 -> obj(v0) },
                providers = obj(row.opt("providers")),
                legacyCapabilities = items(row.opt("legacyCapabilities")) { v0 -> text(v0) },
                optional = items(row.opt("optional")) { v0 -> text(v0) },
            )
        }
    }

    data class PermissionAudit(
        val modules: List<PermissionModule>,
        val warnings: List<Issue>,
        val scope: String,
        val authenticated: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): PermissionAudit = PermissionAudit(
                modules = items(row.opt("modules")) { v0 -> PermissionModule.fromJson(obj(v0)) },
                warnings = items(row.opt("warnings")) { v0 -> Issue.fromJson(obj(v0)) },
                scope = text(row.opt("scope")),
                authenticated = flag(row.opt("authenticated")),
            )
        }
    }

    data class PermissionDecision(
        val allowed: Boolean,
        val code: String?,
        val provider: String?,
        val version: String?,
        val normalized: String?,
        val deprecated: Boolean?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): PermissionDecision = PermissionDecision(
                allowed = flag(row.opt("allowed")),
                code = optional(row.opt("code")) { v0 -> text(v0) },
                provider = optional(row.opt("provider")) { v0 -> text(v0) },
                version = optional(row.opt("version")) { v0 -> text(v0) },
                normalized = optional(row.opt("normalized")) { v0 -> text(v0) },
                deprecated = optional(row.opt("deprecated")) { v0 -> flag(v0) },
            )
        }
    }

    data class DependencyEdge(
        val module: String,
        val capability: String,
        val optional: Boolean,
        val requirement: Any?,
        val candidates: List<String>,
        val satisfiedBy: String?,
        val issue: String?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): DependencyEdge = DependencyEdge(
                module = text(row.opt("module")),
                capability = text(row.opt("capability")),
                optional = flag(row.opt("optional")),
                requirement = optional(row.opt("requirement")) { v0 -> jsonValue(v0) },
                candidates = items(row.opt("candidates")) { v0 -> text(v0) },
                satisfiedBy = optional(row.opt("satisfiedBy")) { v0 -> text(v0) },
                issue = optional(row.opt("issue")) { v0 -> text(v0) },
            )
        }
    }

    data class BlockedModule(
        val module: String,
        val errors: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): BlockedModule = BlockedModule(
                module = text(row.opt("module")),
                errors = items(row.opt("errors")) { v0 -> text(v0) },
            )
        }
    }

    data class DependencyGraph(
        val valid: Boolean,
        val order: List<String>,
        val blocked: List<BlockedModule>,
        val cycles: List<List<String>>,
        val edges: List<DependencyEdge>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): DependencyGraph = DependencyGraph(
                valid = flag(row.opt("valid")),
                order = items(row.opt("order")) { v0 -> text(v0) },
                blocked = items(row.opt("blocked")) { v0 -> BlockedModule.fromJson(obj(v0)) },
                cycles = items(row.opt("cycles")) { v0 -> items(v0) { v1 -> text(v1) } },
                edges = items(row.opt("edges")) { v0 -> DependencyEdge.fromJson(obj(v0)) },
            )
        }
    }

    data class ContractEntry(
        val module: String,
        val capability: String,
        val method: String,
        val version: String?,
        val contract: JSONObject,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ContractEntry = ContractEntry(
                module = text(row.opt("module")),
                capability = text(row.opt("capability")),
                method = text(row.opt("method")),
                version = optional(row.opt("version")) { v0 -> text(v0) },
                contract = obj(row.opt("contract")),
            )
        }
    }

    data class ContractCoverage(
        val module: String,
        val declaredMethods: Long,
        val covered: Long,
        val unversionedProviders: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ContractCoverage = ContractCoverage(
                module = text(row.opt("module")),
                declaredMethods = unsigned(row.opt("declaredMethods")),
                covered = unsigned(row.opt("covered")),
                unversionedProviders = unsigned(row.opt("unversionedProviders")),
            )
        }
    }

    data class ContractList(
        val declaredMethods: Long,
        val covered: Long,
        val resultOnly: Long?,
        val contracts: List<ContractEntry>,
        val modules: List<ContractCoverage>?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ContractList = ContractList(
                declaredMethods = unsigned(row.opt("declaredMethods")),
                covered = unsigned(row.opt("covered")),
                resultOnly = optional(row.opt("resultOnly")) { v0 -> unsigned(v0) },
                contracts = items(row.opt("contracts")) { v0 -> ContractEntry.fromJson(obj(v0)) },
                modules = optional(row.opt("modules")) { v0 -> items(v0) { v1 -> ContractCoverage.fromJson(obj(v1)) } },
            )
        }
    }

    data class ContractChange(
        val module: String,
        val capability: String?,
        val method: String?,
        val severity: String,
        val code: String,
        val beforeVersion: String?,
        val afterVersion: String?,
        val majorIncreased: Boolean?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ContractChange = ContractChange(
                module = text(row.opt("module")),
                capability = optional(row.opt("capability")) { v0 -> text(v0) },
                method = optional(row.opt("method")) { v0 -> text(v0) },
                severity = text(row.opt("severity")),
                code = text(row.opt("code")),
                beforeVersion = optional(row.opt("beforeVersion")) { v0 -> text(v0) },
                afterVersion = optional(row.opt("afterVersion")) { v0 -> text(v0) },
                majorIncreased = optional(row.opt("majorIncreased")) { v0 -> flag(v0) },
            )
        }
    }

    data class ContractDiff(
        val breaking: Long,
        val review: Long,
        val compatible: Long,
        val withoutMajorIncrease: Long,
        val unknownBaselineVersions: Long,
        val changes: List<ContractChange>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ContractDiff = ContractDiff(
                breaking = unsigned(row.opt("breaking")),
                review = unsigned(row.opt("review")),
                compatible = unsigned(row.opt("compatible")),
                withoutMajorIncrease = unsigned(row.opt("withoutMajorIncrease")),
                unknownBaselineVersions = unsigned(row.opt("unknownBaselineVersions")),
                changes = items(row.opt("changes")) { v0 -> ContractChange.fromJson(obj(v0)) },
            )
        }
    }

    data class ContractCheck(
        val valid: Boolean,
        val checkedArguments: Boolean,
        val checkedResult: Boolean,
        val deprecated: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ContractCheck = ContractCheck(
                valid = flag(row.opt("valid")),
                checkedArguments = flag(row.opt("checkedArguments")),
                checkedResult = flag(row.opt("checkedResult")),
                deprecated = flag(row.opt("deprecated")),
            )
        }
    }

    data class GovernanceReport(
        val permissions: PermissionAudit,
        val dependencies: DependencyGraph,
        val contracts: ContractList,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): GovernanceReport = GovernanceReport(
                permissions = PermissionAudit.fromJson(obj(row.opt("permissions"))),
                dependencies = DependencyGraph.fromJson(obj(row.opt("dependencies"))),
                contracts = ContractList.fromJson(obj(row.opt("contracts"))),
            )
        }
    }

    data class StorageInfo(
        val module: String,
        val revision: Long,
        val usedBytes: Long,
        val quotaBytes: Long,
        val maxKeys: Long,
        val maxValueBytes: Long,
        val keys: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): StorageInfo = StorageInfo(
                module = text(row.opt("module")),
                revision = unsigned(row.opt("revision")),
                usedBytes = unsigned(row.opt("usedBytes")),
                quotaBytes = unsigned(row.opt("quotaBytes")),
                maxKeys = unsigned(row.opt("maxKeys")),
                maxValueBytes = unsigned(row.opt("maxValueBytes")),
                keys = items(row.opt("keys")) { v0 -> text(v0) },
            )
        }
    }

    data class StorageValue(
        val module: String,
        val revision: Long,
        val key: String,
        val value: Any,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): StorageValue = StorageValue(
                module = text(row.opt("module")),
                revision = unsigned(row.opt("revision")),
                key = text(row.opt("key")),
                value = jsonValue(row.opt("value")),
            )
        }
    }

    data class StorageChange(
        val module: String,
        val revision: Long,
        val changed: Boolean,
        val usedBytes: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): StorageChange = StorageChange(
                module = text(row.opt("module")),
                revision = unsigned(row.opt("revision")),
                changed = flag(row.opt("changed")),
                usedBytes = unsigned(row.opt("usedBytes")),
            )
        }
    }

    data class LogReceipt(
        val seq: Long,
        val rotated: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): LogReceipt = LogReceipt(
                seq = unsigned(row.opt("seq")),
                rotated = unsigned(row.opt("rotated")),
            )
        }
    }

    data class LogRecord(
        val seq: Long,
        val timeMs: Long,
        val level: String,
        val message: String,
        val fields: JSONObject,
        val module: String?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): LogRecord = LogRecord(
                seq = unsigned(row.opt("seq")),
                timeMs = unsigned(row.opt("timeMs")),
                level = text(row.opt("level")),
                message = text(row.opt("message")),
                fields = obj(row.opt("fields")),
                module = optional(row.opt("module")) { v0 -> text(v0) },
            )
        }
    }

    data class LogPage(
        val module: String,
        val oldest: Long?,
        val cursor: Long,
        val more: Boolean,
        val gap: Boolean,
        val entries: List<LogRecord>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): LogPage = LogPage(
                module = text(row.opt("module")),
                oldest = optional(row.opt("oldest")) { v0 -> unsigned(v0) },
                cursor = unsigned(row.opt("cursor")),
                more = flag(row.opt("more")),
                gap = flag(row.opt("gap")),
                entries = items(row.opt("entries")) { v0 -> LogRecord.fromJson(obj(v0)) },
            )
        }
    }

    data class LogExport(
        val module: String,
        val oldest: Long?,
        val cursor: Long,
        val more: Boolean,
        val gap: Boolean,
        val jsonl: String,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): LogExport = LogExport(
                module = text(row.opt("module")),
                oldest = optional(row.opt("oldest")) { v0 -> unsigned(v0) },
                cursor = unsigned(row.opt("cursor")),
                more = flag(row.opt("more")),
                gap = flag(row.opt("gap")),
                jsonl = text(row.opt("jsonl")),
            )
        }
    }

    data class LogSearch(
        val entries: List<LogRecord>,
        val cursors: JSONObject,
        val gaps: List<String>,
        val more: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): LogSearch = LogSearch(
                entries = items(row.opt("entries")) { v0 -> LogRecord.fromJson(obj(v0)) },
                cursors = obj(row.opt("cursors")),
                gaps = items(row.opt("gaps")) { v0 -> text(v0) },
                more = flag(row.opt("more")),
            )
        }
    }

    data class LogTail(
        val module: String,
        val lines: List<String>,
        val truncated: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): LogTail = LogTail(
                module = text(row.opt("module")),
                lines = items(row.opt("lines")) { v0 -> text(v0) },
                truncated = flag(row.opt("truncated")),
            )
        }
    }

    data class BackupArchive(
        val sha256: String,
        val body: String,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): BackupArchive = BackupArchive(
                sha256 = text(row.opt("sha256")),
                body = text(row.opt("body")),
            )
        }
    }

    data class BackupCheck(
        val module: String,
        val schemaVersion: Long,
        val createdMs: Long,
        val keys: List<String>,
        val valid: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): BackupCheck = BackupCheck(
                module = text(row.opt("module")),
                schemaVersion = unsigned(row.opt("schemaVersion")),
                createdMs = unsigned(row.opt("createdMs")),
                keys = items(row.opt("keys")) { v0 -> text(v0) },
                valid = flag(row.opt("valid")),
            )
        }
    }

    data class FieldChange(
        val key: String,
        val before: Any,
        val after: Any,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): FieldChange = FieldChange(
                key = text(row.opt("key")),
                before = jsonValue(row.opt("before")),
                after = jsonValue(row.opt("after")),
            )
        }
    }

    data class BackupPreview(
        val snapshot: ConfigSnapshot,
        val changes: List<FieldChange>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): BackupPreview = BackupPreview(
                snapshot = ConfigSnapshot.fromJson(obj(row.opt("snapshot"))),
                changes = items(row.opt("changes")) { v0 -> FieldChange.fromJson(obj(v0)) },
            )
        }
    }

    data class ConfigSnapshot(
        val module: String,
        val schemaVersion: Long,
        val revision: Long,
        val values: JSONObject,
        val restoreDigest: String?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ConfigSnapshot = ConfigSnapshot(
                module = text(row.opt("module")),
                schemaVersion = unsigned(row.opt("schemaVersion")),
                revision = unsigned(row.opt("revision")),
                values = obj(row.opt("values")),
                restoreDigest = optional(row.opt("restoreDigest")) { v0 -> text(v0) },
            )
        }
    }

    data class ConfigChange(
        val revision: Long,
        val changed: Boolean,
        val commit: String?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ConfigChange = ConfigChange(
                revision = unsigned(row.opt("revision")),
                changed = flag(row.opt("changed")),
                commit = optional(row.opt("commit")) { v0 -> text(v0) },
            )
        }
    }

    data class ConfigCheck(
        val valid: Boolean,
        val schemaVersion: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ConfigCheck = ConfigCheck(
                valid = flag(row.opt("valid")),
                schemaVersion = unsigned(row.opt("schemaVersion")),
            )
        }
    }

    data class ConfigMigration(
        val schemaVersion: Long,
        val values: JSONObject,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ConfigMigration = ConfigMigration(
                schemaVersion = unsigned(row.opt("schemaVersion")),
                values = obj(row.opt("values")),
            )
        }
    }

    data class ConfigRevision(
        val revision: Long,
        val stage: String,
        val schemaVersion: Long,
        val keys: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ConfigRevision = ConfigRevision(
                revision = unsigned(row.opt("revision")),
                stage = text(row.opt("stage")),
                schemaVersion = unsigned(row.opt("schemaVersion")),
                keys = items(row.opt("keys")) { v0 -> text(v0) },
            )
        }
    }

    data class ConfigHistory(
        val revision: Long,
        val history: List<ConfigRevision>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ConfigHistory = ConfigHistory(
                revision = unsigned(row.opt("revision")),
                history = items(row.opt("history")) { v0 -> ConfigRevision.fromJson(obj(v0)) },
            )
        }
    }

    data class ConfigRollback(
        val revision: Long,
        val reverted: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ConfigRollback = ConfigRollback(
                revision = unsigned(row.opt("revision")),
                reverted = unsigned(row.opt("reverted")),
            )
        }
    }

    data class TaskJob(
        val kind: String,
        val module: String?,
        val capability: String?,
        val method: String?,
        val event: String?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): TaskJob = TaskJob(
                kind = text(row.opt("kind")),
                module = optional(row.opt("module")) { v0 -> text(v0) },
                capability = optional(row.opt("capability")) { v0 -> text(v0) },
                method = optional(row.opt("method")) { v0 -> text(v0) },
                event = optional(row.opt("event")) { v0 -> text(v0) },
            )
        }
    }

    data class TaskInfo(
        val id: Long,
        val job: TaskJob,
        val state: String,
        val progress: Long,
        val createdMs: Long,
        val updatedMs: Long,
        val result: Any?,
        val error: String?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): TaskInfo = TaskInfo(
                id = unsigned(row.opt("id")),
                job = TaskJob.fromJson(obj(row.opt("job"))),
                state = text(row.opt("state")),
                progress = unsigned(row.opt("progress")),
                createdMs = unsigned(row.opt("createdMs")),
                updatedMs = unsigned(row.opt("updatedMs")),
                result = optional(row.opt("result")) { v0 -> jsonValue(v0) },
                error = optional(row.opt("error")) { v0 -> text(v0) },
            )
        }
    }

    data class TaskList(
        val tasks: List<TaskInfo>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): TaskList = TaskList(
                tasks = items(row.opt("tasks")) { v0 -> TaskInfo.fromJson(obj(v0)) },
            )
        }
    }

    data class TaskPage(
        val tasks: List<TaskInfo>,
        val cursor: Long,
        val more: Boolean,
        val gap: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): TaskPage = TaskPage(
                tasks = items(row.opt("tasks")) { v0 -> TaskInfo.fromJson(obj(v0)) },
                cursor = unsigned(row.opt("cursor")),
                more = flag(row.opt("more")),
                gap = flag(row.opt("gap")),
            )
        }
    }

    data class TaskCounts(
        val total: Long,
        val active: Long,
        val failed: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): TaskCounts = TaskCounts(
                total = unsigned(row.opt("total")),
                active = unsigned(row.opt("active")),
                failed = unsigned(row.opt("failed")),
            )
        }
    }

    data class EventCounts(
        val pending: Long,
        val delivered: Long,
        val confirmed: Long,
        val dead: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): EventCounts = EventCounts(
                pending = unsigned(row.opt("pending")),
                delivered = unsigned(row.opt("delivered")),
                confirmed = unsigned(row.opt("confirmed")),
                dead = unsigned(row.opt("dead")),
            )
        }
    }

    data class EventRef(
        val seq: Long,
        val event: String,
        val attempts: Long?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): EventRef = EventRef(
                seq = unsigned(row.opt("seq")),
                event = text(row.opt("event")),
                attempts = optional(row.opt("attempts")) { v0 -> unsigned(v0) },
            )
        }
    }

    data class EventSummary(
        val counts: EventCounts,
        val dead: List<EventRef>,
        val delivered: List<EventRef>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): EventSummary = EventSummary(
                counts = EventCounts.fromJson(obj(row.opt("counts"))),
                dead = items(row.opt("dead")) { v0 -> EventRef.fromJson(obj(v0)) },
                delivered = items(row.opt("delivered")) { v0 -> EventRef.fromJson(obj(v0)) },
            )
        }
    }

    data class EventRecord(
        val seq: Long,
        val event: String,
        val source: String,
        val payload: Any,
        val delivered: Boolean,
        val deliveries: List<Any>,
        val idempotencyKey: String?,
        val attempts: Long,
        val confirmed: Boolean,
        val deadLetter: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): EventRecord = EventRecord(
                seq = unsigned(row.opt("seq")),
                event = text(row.opt("event")),
                source = text(row.opt("source")),
                payload = jsonValue(row.opt("payload")),
                delivered = flag(row.opt("delivered")),
                deliveries = items(row.opt("deliveries")) { v0 -> jsonValue(v0) },
                idempotencyKey = optional(row.opt("idempotency_key")) { v0 -> text(v0) },
                attempts = unsigned(row.opt("attempts")),
                confirmed = flag(row.opt("confirmed")),
                deadLetter = flag(row.opt("deadLetter")),
            )
        }
    }

    data class EventQueue(
        val events: List<EventRecord>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): EventQueue = EventQueue(
                events = items(row.opt("events")) { v0 -> EventRecord.fromJson(obj(v0)) },
            )
        }
    }

    data class EventPage(
        val events: List<EventRecord>,
        val cursor: Long,
        val more: Boolean,
        val gap: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): EventPage = EventPage(
                events = items(row.opt("events")) { v0 -> EventRecord.fromJson(obj(v0)) },
                cursor = unsigned(row.opt("cursor")),
                more = flag(row.opt("more")),
                gap = flag(row.opt("gap")),
            )
        }
    }

    data class Subscription(
        val module: String,
        val event: String,
        val priority: Long,
        val filter: JSONObject?,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): Subscription = Subscription(
                module = text(row.opt("module")),
                event = text(row.opt("event")),
                priority = integer(row.opt("priority")),
                filter = optional(row.opt("filter")) { v0 -> obj(v0) },
            )
        }
    }

    data class Subscriptions(
        val subscriptions: List<Subscription>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): Subscriptions = Subscriptions(
                subscriptions = items(row.opt("subscriptions")) { v0 -> Subscription.fromJson(obj(v0)) },
            )
        }
    }

    data class MetricGroup(
        val operation: String,
        val minuteMs: Long?,
        val calls: Long,
        val failures: Long,
        val timeouts: Long,
        val successRate: Double,
        val meanUs: Long,
        val p50Us: Long,
        val p95Us: Long,
        val p99Us: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): MetricGroup = MetricGroup(
                operation = text(row.opt("operation")),
                minuteMs = optional(row.opt("minuteMs")) { v0 -> unsigned(v0) },
                calls = unsigned(row.opt("calls")),
                failures = unsigned(row.opt("failures")),
                timeouts = unsigned(row.opt("timeouts")),
                successRate = number(row.opt("successRate")),
                meanUs = unsigned(row.opt("meanUs")),
                p50Us = unsigned(row.opt("p50Us")),
                p95Us = unsigned(row.opt("p95Us")),
                p99Us = unsigned(row.opt("p99Us")),
            )
        }
    }

    data class MetricsReport(
        val enabled: Boolean,
        val capacity: Long,
        val samples: Long,
        val groups: List<MetricGroup>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): MetricsReport = MetricsReport(
                enabled = flag(row.opt("enabled")),
                capacity = unsigned(row.opt("capacity")),
                samples = unsigned(row.opt("samples")),
                groups = items(row.opt("groups")) { v0 -> MetricGroup.fromJson(obj(v0)) },
            )
        }
    }

    data class MetricsState(
        val enabled: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): MetricsState = MetricsState(
                enabled = flag(row.opt("enabled")),
            )
        }
    }

    data class ScheduleSpec(
        val module: String,
        val capability: String,
        val method: String,
        val delaySec: Long,
        val everySec: Long?,
        val afterTask: Long?,
        val retries: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ScheduleSpec = ScheduleSpec(
                module = text(row.opt("module")),
                capability = text(row.opt("capability")),
                method = text(row.opt("method")),
                delaySec = unsigned(row.opt("delaySec")),
                everySec = optional(row.opt("everySec")) { v0 -> unsigned(v0) },
                afterTask = optional(row.opt("afterTask")) { v0 -> unsigned(v0) },
                retries = unsigned(row.opt("retries")),
            )
        }
    }

    data class Schedule(
        val id: Long,
        val spec: ScheduleSpec,
        val paused: Boolean,
        val nextMs: Long?,
        val taskId: Long?,
        val waiting: Boolean,
        val retriesUsed: Long,
        val last: String,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): Schedule = Schedule(
                id = unsigned(row.opt("id")),
                spec = ScheduleSpec.fromJson(obj(row.opt("spec"))),
                paused = flag(row.opt("paused")),
                nextMs = optional(row.opt("nextMs")) { v0 -> unsigned(v0) },
                taskId = optional(row.opt("taskId")) { v0 -> unsigned(v0) },
                waiting = flag(row.opt("waiting")),
                retriesUsed = unsigned(row.opt("retriesUsed")),
                last = text(row.opt("last")),
            )
        }
    }

    data class ScheduleList(
        val plans: List<Schedule>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ScheduleList = ScheduleList(
                plans = items(row.opt("plans")) { v0 -> Schedule.fromJson(obj(v0)) },
            )
        }
    }

    data class ScheduleAction(
        val schedule: Long,
        val action: String,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ScheduleAction = ScheduleAction(
                schedule = unsigned(row.opt("schedule")),
                action = text(row.opt("action")),
            )
        }
    }

    data class StartedTask(
        val schedule: Long,
        val task: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): StartedTask = StartedTask(
                schedule = unsigned(row.opt("schedule")),
                task = unsigned(row.opt("task")),
            )
        }
    }

    data class ScheduleTick(
        val started: List<StartedTask>,
        val plans: List<Schedule>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ScheduleTick = ScheduleTick(
                started = items(row.opt("started")) { v0 -> StartedTask.fromJson(obj(v0)) },
                plans = items(row.opt("plans")) { v0 -> Schedule.fromJson(obj(v0)) },
            )
        }
    }

    data class ServicePlan(
        val valid: Boolean,
        val target: String?,
        val order: List<String>,
        val blocked: List<String>,
        val issues: List<Issue>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ServicePlan = ServicePlan(
                valid = flag(row.opt("valid")),
                target = optional(row.opt("target")) { v0 -> text(v0) },
                order = items(row.opt("order")) { v0 -> text(v0) },
                blocked = items(row.opt("blocked")) { v0 -> text(v0) },
                issues = items(row.opt("issues")) { v0 -> Issue.fromJson(obj(v0)) },
            )
        }
    }

    data class ServiceInfo(
        val module: String,
        val name: String,
        val valid: Boolean,
        val probe: JSONObject?,
        val actions: List<String>,
        val version: String,
        val dependsOn: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ServiceInfo = ServiceInfo(
                module = text(row.opt("module")),
                name = text(row.opt("name")),
                valid = flag(row.opt("valid")),
                probe = optional(row.opt("probe")) { v0 -> obj(v0) },
                actions = items(row.opt("actions")) { v0 -> text(v0) },
                version = text(row.opt("version")),
                dependsOn = items(row.opt("dependsOn")) { v0 -> text(v0) },
            )
        }
    }

    data class ServiceList(
        val services: List<ServiceInfo>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ServiceList = ServiceList(
                services = items(row.opt("services")) { v0 -> ServiceInfo.fromJson(obj(v0)) },
            )
        }
    }

    data class Diagnostics(
        val modules: Long,
        val providers: Long,
        val servicePlan: ServicePlan,
        val tasks: TaskCounts?,
        val events: EventCounts?,
        val conflictCount: Long,
        val issues: List<Issue>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): Diagnostics = Diagnostics(
                modules = unsigned(row.opt("modules")),
                providers = unsigned(row.opt("providers")),
                servicePlan = ServicePlan.fromJson(obj(row.opt("servicePlan"))),
                tasks = optional(row.opt("tasks")) { v0 -> TaskCounts.fromJson(obj(v0)) },
                events = optional(row.opt("events")) { v0 -> EventCounts.fromJson(obj(v0)) },
                conflictCount = unsigned(row.opt("conflictCount")),
                issues = items(row.opt("issues")) { v0 -> Issue.fromJson(obj(v0)) },
            )
        }
    }

    data class SystemInfo(
        val name: String,
        val version: String,
        val versionCode: Long,
        val apiVersion: Long,
        val root: Boolean,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): SystemInfo = SystemInfo(
                name = text(row.opt("name")),
                version = text(row.opt("version")),
                versionCode = unsigned(row.opt("versionCode")),
                apiVersion = unsigned(row.opt("apiVersion")),
                root = flag(row.opt("root")),
            )
        }
    }

    data class ModuleInfo(
        val id: String,
        val name: String,
        val directory: String,
        val author: String,
        val description: String,
        val enabled: Boolean,
        val hasWebUi: Boolean,
        val pendingUpdate: Boolean,
        val apiVersion: Long,
        val version: String,
        val versionCode: Long,
        val groups: List<String>,
        val requires: List<String>,
        val optionalRequires: List<String>,
        val conflicts: List<String>,
        val provides: JSONObject,
        val valid: Boolean,
        val errors: List<String>,
        val warnings: List<String>,
        val effectiveCapabilities: List<String>,
        val optionalCapabilities: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ModuleInfo = ModuleInfo(
                id = text(row.opt("id")),
                name = text(row.opt("name")),
                directory = text(row.opt("directory")),
                author = text(row.opt("author")),
                description = text(row.opt("description")),
                enabled = flag(row.opt("enabled")),
                hasWebUi = flag(row.opt("hasWebUi")),
                pendingUpdate = flag(row.opt("pendingUpdate")),
                apiVersion = unsigned(row.opt("apiVersion")),
                version = text(row.opt("version")),
                versionCode = unsigned(row.opt("versionCode")),
                groups = items(row.opt("groups")) { v0 -> text(v0) },
                requires = items(row.opt("requires")) { v0 -> text(v0) },
                optionalRequires = items(row.opt("optionalRequires")) { v0 -> text(v0) },
                conflicts = items(row.opt("conflicts")) { v0 -> text(v0) },
                provides = obj(row.opt("provides")),
                valid = flag(row.opt("valid")),
                errors = items(row.opt("errors")) { v0 -> text(v0) },
                warnings = items(row.opt("warnings")) { v0 -> text(v0) },
                effectiveCapabilities = items(row.opt("effectiveCapabilities")) { v0 -> text(v0) },
                optionalCapabilities = items(row.opt("optionalCapabilities")) { v0 -> text(v0) },
            )
        }
    }

    data class GroupInfo(
        val id: String,
        val title: String,
        val description: String,
        val order: Long,
        val capabilities: List<String>,
        val members: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): GroupInfo = GroupInfo(
                id = text(row.opt("id")),
                title = text(row.opt("title")),
                description = text(row.opt("description")),
                order = integer(row.opt("order")),
                capabilities = items(row.opt("capabilities")) { v0 -> text(v0) },
                members = items(row.opt("members")) { v0 -> text(v0) },
            )
        }
    }

    data class ProviderInfo(
        val module: String,
        val capability: String,
        val available: Boolean,
        val moduleOnly: Boolean,
        val queries: List<String>,
        val tasks: List<String>,
        val transport: String,
        val entry: String,
        val classpath: String?,
        val className: String?,
        val binderService: String?,
        val priority: Long,
        val version: String,
        val methods: List<String>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ProviderInfo = ProviderInfo(
                module = text(row.opt("module")),
                capability = text(row.opt("capability")),
                available = flag(row.opt("available")),
                moduleOnly = flag(row.opt("moduleOnly")),
                queries = items(row.opt("queries")) { v0 -> text(v0) },
                tasks = items(row.opt("tasks")) { v0 -> text(v0) },
                transport = text(row.opt("transport")),
                entry = text(row.opt("entry")),
                classpath = optional(row.opt("classpath")) { v0 -> text(v0) },
                className = optional(row.opt("class")) { v0 -> text(v0) },
                binderService = optional(row.opt("binderService")) { v0 -> text(v0) },
                priority = integer(row.opt("priority")),
                version = text(row.opt("version")),
                methods = items(row.opt("methods")) { v0 -> text(v0) },
            )
        }
    }

    data class ProviderHealth(
        val providers: List<ProviderInfo>,
        val count: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ProviderHealth = ProviderHealth(
                providers = items(row.opt("providers")) { v0 -> ProviderInfo.fromJson(obj(v0)) },
                count = unsigned(row.opt("count")),
            )
        }
    }

    data class ModuleList(
        val modules: List<JSONObject>,
        val installedCount: Long,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): ModuleList = ModuleList(
                modules = items(row.opt("modules")) { v0 -> obj(v0) },
                installedCount = unsigned(row.opt("installedCount")),
            )
        }
    }

    data class GroupList(
        val groups: List<JSONObject>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): GroupList = GroupList(
                groups = items(row.opt("groups")) { v0 -> obj(v0) },
            )
        }
    }

    data class DashboardSnapshot(
        val modulesList: ModuleList,
        val groupsList: GroupList,
        val systemInfo: SystemInfo,
        val zygiskStatus: JSONObject,
        val zygiskPlan: JSONObject,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): DashboardSnapshot = DashboardSnapshot(
                modulesList = ModuleList.fromJson(obj(row.opt("modules.list"))),
                groupsList = GroupList.fromJson(obj(row.opt("groups.list"))),
                systemInfo = SystemInfo.fromJson(obj(row.opt("system.info"))),
                zygiskStatus = obj(row.opt("zygisk.status")),
                zygiskPlan = obj(row.opt("zygisk.plan")),
            )
        }
    }

    data class DashboardRuntime(
        val diagnosticsSummary: Section<Diagnostics>,
        val servicesList: Section<ServiceList>,
        val tasksList: Section<TaskList>,
        val eventsSummary: Section<EventSummary>,
        val metricsSummary: Section<MetricsReport>,
        val schedulerList: Section<ScheduleList>,
    ) {
        companion object {
            @JvmStatic
            fun fromJson(row: JSONObject): DashboardRuntime = DashboardRuntime(
                diagnosticsSummary = section(row.opt("diagnostics.summary"), Diagnostics::fromJson),
                servicesList = section(row.opt("services.list"), ServiceList::fromJson),
                tasksList = section(row.opt("tasks.list"), TaskList::fromJson),
                eventsSummary = section(row.opt("events.summary"), EventSummary::fromJson),
                metricsSummary = section(row.opt("metrics.summary"), MetricsReport::fromJson),
                schedulerList = section(row.opt("scheduler.list"), ScheduleList::fromJson),
            )
        }
    }

    @JvmStatic
    fun permissionsAudit(): PermissionAudit =
        PermissionAudit.fromJson(ChiribanaNative.permissionsAudit())

    @JvmStatic
    fun permissionsCheck(caller: String, capability: String, method: String): PermissionDecision =
        PermissionDecision.fromJson(ChiribanaNative.permissionsCheck(caller, capability, method))

    @JvmStatic
    fun versionsResolve(capability: String, method: String, range: String): PermissionDecision =
        PermissionDecision.fromJson(ChiribanaNative.versionsResolve(capability, method, range))

    @JvmStatic
    fun dependenciesGraph(): DependencyGraph =
        DependencyGraph.fromJson(ChiribanaNative.dependenciesGraph())

    @JvmStatic
    fun contractsList(): ContractList =
        ContractList.fromJson(ChiribanaNative.contractsList())

    @JvmStatic
    fun contractsDiff(baseline: JSONObject): ContractDiff =
        ContractDiff.fromJson(ChiribanaNative.contractsDiff(baseline))

    @JvmStatic
    fun contractsCheck(module: String, capability: String, method: String, sample: JSONObject): ContractCheck =
        ContractCheck.fromJson(ChiribanaNative.contractsCheck(module, capability, method, sample))

    @JvmStatic
    fun governanceReport(): GovernanceReport =
        GovernanceReport.fromJson(ChiribanaNative.governanceReport())

    @JvmStatic
    fun commandsList(): CommandCatalog =
        CommandCatalog.fromJson(ChiribanaNative.commandsList())

    @JvmStatic
    fun storageInfo(module: String): StorageInfo =
        StorageInfo.fromJson(ChiribanaNative.storageInfo(module))

    @JvmStatic
    fun storageGet(module: String, key: String): StorageValue =
        StorageValue.fromJson(ChiribanaNative.storageGet(module, key))

    @JvmStatic
    fun storagePut(module: String, key: String, value: Any?, revision: Long? = null): StorageChange =
        StorageChange.fromJson(ChiribanaNative.storagePut(module, key, value, revision))

    @JvmStatic
    fun storageRemove(module: String, key: String, revision: Long? = null): StorageChange =
        StorageChange.fromJson(ChiribanaNative.storageRemove(module, key, revision))

    @JvmStatic
    fun appendLog(module: String, level: String, message: String, fields: JSONObject = JSONObject()): LogReceipt =
        LogReceipt.fromJson(ChiribanaNative.appendLog(module, level, message, fields))

    @JvmStatic
    fun queryLogs(module: String, minimum: String = "debug", since: Long = 0, limit: Int = 100): LogPage =
        LogPage.fromJson(ChiribanaNative.queryLogs(module, minimum, since, limit))

    @JvmStatic
    fun exportLogs(module: String, minimum: String = "debug", since: Long = 0, limit: Int = 100): LogExport =
        LogExport.fromJson(ChiribanaNative.exportLogs(module, minimum, since, limit))

    @JvmStatic
    fun searchLogs(filter: JSONObject): LogSearch =
        LogSearch.fromJson(ChiribanaNative.searchLogs(filter))

    @JvmStatic
    fun tailLogs(module: String, limit: Int = 80): LogTail =
        LogTail.fromJson(ChiribanaNative.tailLogs(module, limit))

    @JvmStatic
    fun createBackup(module: String, vararg fields: String): BackupArchive =
        BackupArchive.fromJson(ChiribanaNative.createBackup(module, *fields))

    @JvmStatic
    fun verifyBackup(module: String, archive: JSONObject): BackupCheck =
        BackupCheck.fromJson(ChiribanaNative.verifyBackup(module, archive))

    @JvmStatic
    fun previewBackup(module: String, archive: JSONObject, vararg fields: String): BackupPreview =
        BackupPreview.fromJson(ChiribanaNative.previewBackup(module, archive, *fields))

    @JvmStatic
    fun applyBackup(module: String, archive: JSONObject, snapshot: JSONObject, vararg fields: String): ConfigChange =
        ConfigChange.fromJson(ChiribanaNative.applyBackup(module, archive, snapshot, *fields))

    @JvmStatic
    fun dashboardSnapshot(): DashboardSnapshot =
        DashboardSnapshot.fromJson(ChiribanaNative.dashboardSnapshot())

    @JvmStatic
    fun dashboardRuntime(): DashboardRuntime =
        DashboardRuntime.fromJson(ChiribanaNative.dashboardRuntime())

    @JvmStatic
    fun diagnostics(): Diagnostics =
        Diagnostics.fromJson(ChiribanaNative.diagnostics())

    @JvmStatic
    fun servicePlan(module: String? = null): ServicePlan =
        ServicePlan.fromJson(ChiribanaNative.servicePlan(module))

    @JvmStatic
    fun metricsSummary(): MetricsReport =
        MetricsReport.fromJson(ChiribanaNative.metricsSummary())

    @JvmStatic
    fun metricsTrend(): MetricsReport =
        MetricsReport.fromJson(ChiribanaNative.metricsTrend())

    @JvmStatic
    fun metricsEnable(): MetricsState =
        MetricsState.fromJson(ChiribanaNative.metricsEnable())

    @JvmStatic
    fun metricsDisable(): MetricsState =
        MetricsState.fromJson(ChiribanaNative.metricsDisable())

    @JvmStatic
    fun clearMetrics(): MetricsState =
        MetricsState.fromJson(ChiribanaNative.clearMetrics())

    @JvmStatic
    fun createSchedule(spec: JSONObject): Schedule =
        Schedule.fromJson(ChiribanaNative.createSchedule(spec))

    @JvmStatic
    fun schedules(): ScheduleList =
        ScheduleList.fromJson(ChiribanaNative.schedules())

    @JvmStatic
    fun pauseSchedule(id: Long): ScheduleAction =
        ScheduleAction.fromJson(ChiribanaNative.pauseSchedule(id))

    @JvmStatic
    fun resumeSchedule(id: Long): ScheduleAction =
        ScheduleAction.fromJson(ChiribanaNative.resumeSchedule(id))

    @JvmStatic
    fun removeSchedule(id: Long): ScheduleAction =
        ScheduleAction.fromJson(ChiribanaNative.removeSchedule(id))

    @JvmStatic
    fun tickSchedules(): ScheduleTick =
        ScheduleTick.fromJson(ChiribanaNative.tickSchedules())

    @JvmStatic
    fun runSchedules(seconds: Long): ScheduleTick =
        ScheduleTick.fromJson(ChiribanaNative.runSchedules(seconds))

    @JvmStatic
    fun configSnapshot(module: String): ConfigSnapshot =
        ConfigSnapshot.fromJson(ChiribanaNative.configSnapshot(module))

    @JvmStatic
    fun commitConfig(module: String, snapshot: JSONObject, changes: JSONObject): ConfigChange =
        ConfigChange.fromJson(ChiribanaNative.commitConfig(module, snapshot, changes))

    @JvmStatic
    fun validateConfig(module: String, changes: JSONObject): ConfigCheck =
        ConfigCheck.fromJson(ChiribanaNative.validateConfig(module, changes))

    @JvmStatic
    fun configTransaction(module: String, changes: JSONObject, revision: Long? = null): ConfigChange =
        ConfigChange.fromJson(ChiribanaNative.configTransaction(module, changes, revision))

    @JvmStatic
    fun migrateConfig(module: String, version: Long, changes: JSONObject): ConfigMigration =
        ConfigMigration.fromJson(ChiribanaNative.migrateConfig(module, version, changes))

    @JvmStatic
    fun configHistory(module: String): ConfigHistory =
        ConfigHistory.fromJson(ChiribanaNative.configHistory(module))

    @JvmStatic
    fun rollbackConfig(module: String, revision: Long): ConfigRollback =
        ConfigRollback.fromJson(ChiribanaNative.rollbackConfig(module, revision))

    @JvmStatic
    fun startTask(module: String, capability: String, method: String): TaskInfo =
        TaskInfo.fromJson(ChiribanaNative.startTask(module, capability, method))

    @JvmStatic
    fun listTasks(): TaskList =
        TaskList.fromJson(ChiribanaNative.listTasks())

    @JvmStatic
    fun task(id: Long): TaskInfo =
        TaskInfo.fromJson(ChiribanaNative.task(id))

    @JvmStatic
    fun cancelTask(id: Long): TaskInfo =
        TaskInfo.fromJson(ChiribanaNative.cancelTask(id))

    @JvmStatic
    fun eventQueue(since: Long = 0, event: String = "*", status: String? = null): EventQueue =
        EventQueue.fromJson(ChiribanaNative.eventQueue(since, event, status))

    @JvmStatic
    fun eventSummary(): EventSummary =
        EventSummary.fromJson(ChiribanaNative.eventSummary())

    @JvmStatic
    fun eventSubscriptions(): Subscriptions =
        Subscriptions.fromJson(ChiribanaNative.eventSubscriptions())

    @JvmStatic
    fun deadEvents(event: String? = null): EventQueue =
        EventQueue.fromJson(ChiribanaNative.deadEvents(event))

    @JvmStatic
    fun acknowledgeEvent(seq: Long): EventRecord =
        EventRecord.fromJson(ChiribanaNative.acknowledgeEvent(seq))

    @JvmStatic
    fun retryEvent(seq: Long): EventRecord =
        EventRecord.fromJson(ChiribanaNative.retryEvent(seq))

    @JvmStatic
    fun retryDeadEvent(seq: Long): EventRecord =
        EventRecord.fromJson(ChiribanaNative.retryDeadEvent(seq))

    @JvmStatic
    fun listModules(): ModuleList =
        ModuleList.fromJson(ChiribanaNative.listModules())

    @JvmStatic
    fun getModule(module: String): ModuleInfo =
        ModuleInfo.fromJson(ChiribanaNative.getModule(module))

    @JvmStatic
    fun listGroups(): GroupList =
        GroupList.fromJson(ChiribanaNative.listGroups())

    @JvmStatic
    fun getGroup(group: String): GroupInfo =
        GroupInfo.fromJson(ChiribanaNative.getGroup(group))

    @JvmStatic
    fun listServices(): ServiceList =
        ServiceList.fromJson(ChiribanaNative.listServices())

    @JvmStatic
    fun getServiceInfo(module: String): ServiceInfo =
        ServiceInfo.fromJson(ChiribanaNative.getServiceInfo(module))

    @JvmStatic
    fun providerHealth(capability: String? = null): ProviderHealth =
        ProviderHealth.fromJson(ChiribanaNative.providerHealth(capability))

    @JvmStatic
    fun eventPage(filter: JSONObject): EventPage =
        EventPage.fromJson(ChiribanaNative.eventPage(filter))

    @JvmStatic
    fun taskPage(filter: JSONObject): TaskPage =
        TaskPage.fromJson(ChiribanaNative.taskPage(filter))

    @JvmStatic
    fun getMenu(group: String, page: String? = null): MenuPage =
        MenuPage.fromJson(ChiribanaNative.getMenu(group, page))

    @JvmStatic
    fun listApps(module: String): ProviderReply =
        ProviderReply.fromJson(ChiribanaNative.listApps(module))

    @JvmStatic
    fun appDetail(module: String, packageName: String): ProviderReply =
        ProviderReply.fromJson(ChiribanaNative.appDetail(module, packageName))

    @JvmStatic
    fun moduleStatus(module: String): ProviderReply =
        ProviderReply.fromJson(ChiribanaNative.moduleStatus(module))

    @JvmStatic
    fun readLogs(module: String, vararg extra: String): ProviderReply =
        ProviderReply.fromJson(ChiribanaNative.readLogs(module, *extra))

    @JvmStatic
    fun exportBackup(module: String, vararg extra: String): ProviderReply =
        ProviderReply.fromJson(ChiribanaNative.exportBackup(module, *extra))

    @JvmStatic
    fun checkUpdate(module: String): ProviderReply =
        ProviderReply.fromJson(ChiribanaNative.checkUpdate(module))

    @JvmStatic
    fun listHooks(): HookList =
        HookList.fromJson(ChiribanaNative.listHooks())
    // END GENERATED COMMANDS
}
