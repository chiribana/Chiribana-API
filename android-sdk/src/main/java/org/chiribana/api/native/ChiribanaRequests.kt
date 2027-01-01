package org.chiribana.api.native

import org.json.JSONArray
import org.json.JSONObject

/** Validated management requests. Run on a background thread. */
object ChiribanaRequests {
    private fun invalid(message: String): Nothing =
        throw ChiribanaNative.ApiFailure("invalid_arguments", message)

    private fun badPage(): Nothing =
        throw ChiribanaNative.ApiFailure("invalid_api_response", "Invalid page or cursor")

    private fun checkLimit(limit: Int) {
        if (limit !in 1..256) invalid("Expected limit 1..256")
    }

    enum class LogLevel(val wire: String) {
        DEBUG("debug"), INFO("info"), WARN("warn"), ERROR("error"), FATAL("fatal")
    }

    data class Page<T, Q>(val data: T, val gaps: List<String>, val checkpoint: Q, val more: Boolean) {
        fun nextRequest(): Q? = if (more) checkpoint else null
    }

    data class LogQuery(
        val module: String,
        val minimum: LogLevel = LogLevel.DEBUG,
        val since: Long = 0,
        val limit: Int = 100,
    ) {
        private fun validate() {
            if (module.isEmpty() || since < 0) invalid("Invalid module or cursor")
            checkLimit(limit)
        }

        private fun <T> page(source: String, cursor: Long, more: Boolean, gap: Boolean, data: T): Page<T, LogQuery> {
            if (source != module || cursor < since || (more && cursor == since)) badPage()
            return Page(data, if (gap) listOf(module) else emptyList(), copy(since = cursor), more)
        }

        fun query(): Page<List<ChiribanaTyped.LogRecord>, LogQuery> {
            validate()
            val p = ChiribanaTyped.queryLogs(module, minimum.wire, since, limit)
            var seq = since
            for (record in p.entries) {
                if (record.seq <= seq || record.seq > p.cursor) badPage()
                seq = record.seq
            }
            if (p.entries.size > limit || (p.more && seq != p.cursor)) badPage()
            return page(p.module, p.cursor, p.more, p.gap, p.entries)
        }

        fun export(): Page<String, LogQuery> {
            validate()
            val p = ChiribanaTyped.exportLogs(module, minimum.wire, since, limit)
            if (p.more && p.jsonl.isEmpty()) badPage()
            return page(p.module, p.cursor, p.more, p.gap, p.jsonl)
        }
    }

    data class LogFilter(
        val modules: List<String>,
        val minimum: LogLevel = LogLevel.DEBUG,
        val contains: String = "",
        val cursors: Map<String, Long> = emptyMap(),
        val limit: Int = 100,
    ) {
        fun toJson(): JSONObject {
            checkLimit(limit)
            if (modules.size !in 1..16 || modules.distinct().size != modules.size ||
                modules.any { it.isEmpty() } || contains.toByteArray().size > 256 ||
                cursors.any { (key, value) -> key !in modules || value < 0 }
            ) invalid("Invalid modules, message filter or cursors")
            val positions = JSONObject()
            for ((key, value) in cursors) positions.put(key, value)
            val filter = JSONObject().put("modules", JSONArray(modules)).put("minimum", minimum.wire)
                .put("contains", contains).put("limit", limit).put("cursors", positions)
            if (filter.toString().toByteArray().size > 16384) invalid("Log filter exceeds 16 KiB")
            return filter
        }

        internal fun page(p: ChiribanaTyped.LogSearch): Page<List<ChiribanaTyped.LogRecord>, LogFilter> {
            if (p.cursors.length() != modules.size || p.entries.size > limit ||
                (p.more && p.entries.isEmpty()) || p.gaps.any { it !in modules }
            ) badPage()
            val positions = modules.associateWith { id ->
                val raw = p.cursors.opt(id)
                val cursor = if (raw is Int) raw.toLong() else (raw as? Long ?: badPage())
                if (cursor < (cursors[id] ?: 0L)) badPage()
                cursor
            }
            val last = cursors.toMutableMap()
            for (record in p.entries) {
                val id = record.module ?: badPage()
                if (record.seq <= (last[id] ?: 0L) || record.seq > (positions[id] ?: badPage())) badPage()
                last[id] = record.seq
            }
            return Page(p.entries, p.gaps, copy(cursors = positions), p.more)
        }

        fun search(): Page<List<ChiribanaTyped.LogRecord>, LogFilter> {
            val request = copy(modules = modules.toList(), cursors = cursors.toMap())
            return request.page(ChiribanaTyped.searchLogs(request.toJson()))
        }
    }

    enum class EventStatus(val wire: String) {
        PENDING("pending"), DELIVERED("delivered"), CONFIRMED("confirmed"), DEAD("dead")
    }

    data class EventQuery(
        val since: Long = 0,
        val event: String? = null,
        val status: EventStatus? = null,
        val limit: Int = 32,
    ) {
        fun toJson(): JSONObject {
            if (since < 0 || limit !in 1..64 ||
                (event != null && (event.isEmpty() || event.toByteArray().size > 256 || '\u0000' in event))
            ) invalid("Invalid event filter, cursor or limit")
            return JSONObject().put("since", since).put("limit", limit)
                .put("event", event).put("status", status?.wire)
        }

        internal fun page(p: ChiribanaTyped.EventPage): Page<List<ChiribanaTyped.EventRecord>, EventQuery> {
            var seq = since
            if (p.cursor < seq || p.events.size > limit || (p.more && p.events.size != limit)) badPage()
            for (record in p.events) {
                val actual = when {
                    record.deadLetter -> EventStatus.DEAD
                    record.confirmed -> EventStatus.CONFIRMED
                    record.delivered -> EventStatus.DELIVERED
                    else -> EventStatus.PENDING
                }
                if (record.seq <= seq || record.seq > p.cursor ||
                    (event != null && event != "*" && event != record.event) ||
                    (status != null && status != actual)
                ) badPage()
                seq = record.seq
            }
            if (p.more && seq != p.cursor) badPage()
            return Page(p.events, if (p.gap) listOf("events") else emptyList(), copy(since = p.cursor), p.more)
        }

        fun query(): Page<List<ChiribanaTyped.EventRecord>, EventQuery> =
            page(ChiribanaTyped.eventPage(toJson()))
    }

    enum class TaskState(val wire: String) {
        QUEUED("queued"), RUNNING("running"), CANCELLING("cancelling"), CANCELLED("cancelled"),
        SUCCEEDED("succeeded"), TIMED_OUT("timed_out"), FAILED("failed"), INTERRUPTED("interrupted")
    }

    data class TaskQuery(
        val before: Long? = null,
        val state: TaskState? = null,
        val limit: Int = 32,
    ) {
        fun toJson(): JSONObject {
            if ((before != null && before < 0) || limit !in 1..64) invalid("Invalid task cursor or limit")
            return JSONObject().put("limit", limit).put("before", before).put("state", state?.wire)
        }

        internal fun page(p: ChiribanaTyped.TaskPage): Page<List<ChiribanaTyped.TaskInfo>, TaskQuery> {
            var previous = before
            if (p.tasks.size > limit || (p.more && p.tasks.size != limit)) badPage()
            for (task in p.tasks) {
                if (task.id <= 0 || (previous != null && task.id >= previous) || task.result != null ||
                    (state != null && state.wire != task.state)
                ) badPage()
                previous = task.id
            }
            if ((p.more && (p.cursor <= 1 || p.cursor != previous)) || (!p.more && p.cursor != 0L)) badPage()
            return Page(p.tasks, if (p.gap) listOf("tasks") else emptyList(), copy(before = p.cursor), p.more)
        }

        fun query(): Page<List<ChiribanaTyped.TaskInfo>, TaskQuery> =
            page(ChiribanaTyped.taskPage(toJson()))
    }

    /** null omits data. JSONObject.NULL explicitly supplies JSON null. */
    data class ContractSample(val args: List<String>? = null, val data: Any? = null) {
        fun toJson(): JSONObject {
            if (args == null && data == null) invalid("Expected args or data")
            val sample = JSONObject()
            if (args != null) sample.put("args", JSONArray(args))
            if (data != null) {
                if (data !== JSONObject.NULL && data !is String && data !is Boolean &&
                    data !is Number && data !is JSONObject && data !is JSONArray
                ) invalid("Expected a JSON value")
                if (data is Number && !data.toDouble().isFinite()) invalid("Expected a finite number")
                sample.put("data", data)
            }
            return sample
        }

        fun check(module: String, capability: String, method: String): ChiribanaTyped.ContractCheck =
            ChiribanaTyped.contractsCheck(module, capability, method, toJson())
    }

    @JvmStatic
    fun scheduleJson(spec: ChiribanaTyped.ScheduleSpec): JSONObject {
        if (spec.delaySec !in 0L..2592000L || spec.retries !in 0L..3L ||
            (spec.everySec != null && spec.everySec !in 10L..2592000L) ||
            (spec.afterTask != null && spec.afterTask <= 0L)
        ) invalid("Invalid schedule timing, dependency or retry count")
        return JSONObject().put("module", spec.module).put("capability", spec.capability)
            .put("method", spec.method).put("delaySec", spec.delaySec).put("retries", spec.retries)
            .put("everySec", spec.everySec).put("afterTask", spec.afterTask)
    }

    @JvmStatic
    fun createSchedule(spec: ChiribanaTyped.ScheduleSpec): ChiribanaTyped.Schedule =
        ChiribanaTyped.createSchedule(scheduleJson(spec))
}
