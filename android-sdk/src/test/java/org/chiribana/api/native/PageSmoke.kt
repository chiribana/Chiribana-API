package org.chiribana.api.native

import org.chiribana.api.native.ChiribanaRequests.EventQuery
import org.chiribana.api.native.ChiribanaRequests.EventStatus
import org.chiribana.api.native.ChiribanaRequests.TaskQuery
import org.chiribana.api.native.ChiribanaRequests.TaskState

/** Read-only tests using the isolated synthetic history in verify-discovery.py. */
object PageSmoke {
    @JvmStatic
    fun main(args: Array<String>) {
        fun rejects(code: String, block: () -> Any) {
            val error = runCatching { block() }.exceptionOrNull()
            check(error is ChiribanaNative.ApiFailure && error.code == code)
        }
        val query = EventQuery(event = "demo:ping", limit = 2)
        val first = query.query()
        check(first.data.map { it.seq } == listOf(1L, 4L) && first.gaps == listOf("events"))
        val next = first.nextRequest()!!.query()
        check(next.data.map { it.seq } == listOf(5L, 6L) && next.gaps.isEmpty())
        check(next.nextRequest() == null && next.checkpoint.query().data.isEmpty())
        val confirmed = query.copy(status = EventStatus.CONFIRMED).query()
        check(confirmed.data.single().seq == 4L && confirmed.checkpoint.since == 6L)
        rejects("invalid_arguments") { EventQuery(event = "界".repeat(86)).query() }
        rejects("invalid_arguments") { EventQuery(since = -1).query() }
        rejects("invalid_api_response") {
            query.page(ChiribanaTyped.EventPage(first.data.reversed(), 4, true, true))
        }
        val tasks = TaskQuery(limit = 2).query()
        check(tasks.data.map { it.id } == listOf(5L, 4L) && tasks.gaps.isEmpty())
        val older = tasks.nextRequest()!!.query()
        check(older.data.map { it.id } == listOf(3L, 1L) && older.gaps == listOf("tasks"))
        check(older.nextRequest() == null && older.checkpoint.query().data.isEmpty())
        val timed = TaskQuery(state = TaskState.TIMED_OUT).query()
        check(timed.data.single().id == 3L && timed.data.single().result == null)
        rejects("invalid_arguments") { TaskQuery(before = -1).query() }
        rejects("invalid_arguments") { TaskQuery(limit = 65).query() }
        rejects("invalid_api_response") {
            tasks.checkpoint.page(ChiribanaTyped.TaskPage(tasks.data, 4, true, false))
        }
        println("Kotlin paging passed")
    }
}
