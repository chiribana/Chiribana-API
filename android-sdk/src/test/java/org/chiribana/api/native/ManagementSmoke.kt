package org.chiribana.api.native

import org.json.JSONObject

/** Device smoke runner. Requires an isolated CLI registry with one status-only provider. */
object ManagementSmoke {
    @JvmStatic
    fun main(args: Array<String>) {
        val id = args.single()
        fun malformed(block: () -> Any) {
            val err = runCatching { block() }.exceptionOrNull()
            check(err is ChiribanaNative.ApiFailure &&
                ChiribanaTyped.errorCode(err.code) == ChiribanaTyped.ErrorCode.INVALID_API_RESPONSE)
        }
        for (raw in listOf(
            "{", ChiribanaNative.success(JSONObject()) + " garbage",
            """{"apiVersion":1,"ok":true,"data":{},"error":null}""",
            """{"apiVersion":1,"ok":"true","data":{}}""",
            """{"apiVersion":1,"ok":false,"error":{"code":3,"message":"m"}}""",
            """{"apiVersion":1,"ok":false,"error":{"code":" ","message":"m"}}""",
            """{"apiVersion":1,"ok":false,"data":null,"error":{"code":"x","message":"m"}}"""
        )) malformed { ChiribanaNative.parseResponse(raw) }
        val unknown = runCatching {
            ChiribanaNative.parseResponse(ChiribanaNative.error("future_code","message"))
        }.exceptionOrNull()
        check(unknown is ChiribanaNative.ApiFailure && unknown.code == "future_code" &&
            ChiribanaTyped.errorCode(unknown.code) == null)
        val value = JSONObject("""{"module":"sample","revision":0,"key":"k","value":null,"extra":42}""")
        check(ChiribanaTyped.StorageValue.fromJson(value).value === JSONObject.NULL)
        for (bad in listOf(-1, false, "1", 1.5, JSONObject.NULL)) {
            malformed { ChiribanaTyped.StorageValue.fromJson(value.put("revision",bad)) }
        }
        value.put("revision",0).remove("value")
        malformed { ChiribanaTyped.StorageValue.fromJson(value) }
        malformed { ChiribanaTyped.TaskList.fromJson(JSONObject("""{"tasks":[null]}""")) }
        val partial = ChiribanaNative.dashboardRuntime()
        val failure = JSONObject("""{"error":{"code":"state_invalid","message":"m"}}""")
        partial.put("metrics.summary", failure)
        val runtime = ChiribanaTyped.DashboardRuntime.fromJson(partial)
        check(runtime.metricsSummary is ChiribanaTyped.Section.Error && runtime.tasksList is ChiribanaTyped.Section.Data)
        failure.put("data",JSONObject())
        malformed { ChiribanaTyped.DashboardRuntime.fromJson(partial) }
        val commands = ChiribanaTyped.commandsList()
        check(commands.count == commands.commands.size.toLong())
        check(ChiribanaTyped.governanceReport().dependencies.valid)
        check(ChiribanaTyped.dashboardSnapshot().systemInfo.apiVersion == 1L)
        check(ChiribanaTyped.dashboardRuntime().eventsSummary is ChiribanaTyped.Section.Data)
        check(ChiribanaTyped.eventSummary().counts.dead == 0L)
        check(ChiribanaTyped.listTasks().tasks.isNotEmpty())
        check(ChiribanaTyped.configHistory(id).revision == 0L)
        check(ChiribanaTyped.eventQueue(status = "dead").events.isEmpty())
        check(ChiribanaTyped.eventSubscriptions().subscriptions.isEmpty())
        val catalog = ChiribanaNative.commandsList()
        check(catalog.getBoolean("requiresRoot") && catalog.getInt("count") == catalog.getJSONArray("commands").length())
        val invalid = runCatching { ChiribanaNative.runSchedules(0) }.exceptionOrNull()
        check(invalid is ChiribanaNative.ApiFailure && invalid.code == "invalid_arguments")
        check(ChiribanaNative.listTasks().has("tasks"))
        check(ChiribanaNative.configHistory(id).has("history"))
        check(ChiribanaNative.eventSubscriptions().has("subscriptions"))
        check(ChiribanaNative.eventQueue().has("events"))
        check(ChiribanaNative.eventQueue(status = "dead").toString() == ChiribanaNative.deadEvents().toString())
        val overflow = runCatching { ChiribanaNative.migrateConfig(id, 4294967296L, JSONObject()) }.exceptionOrNull()
        check(overflow is ChiribanaNative.ApiFailure && overflow.code == "invalid_arguments")
        val baseline = ChiribanaNative.governanceReport()
        check(baseline.getJSONObject("contracts").getInt("covered") == 1)
        check(ChiribanaNative.contractsDiff(baseline).getJSONArray("changes").length() == 0)
        check(ChiribanaNative.dependenciesGraph().getBoolean("valid"))
        check(!ChiribanaNative.permissionsCheck(id, "status", "get").getBoolean("allowed"))
        val example = JSONObject("""{"args":[],"data":{}}""")
        check(ChiribanaNative.contractsCheck(id, "status", "get", example).getBoolean("valid"))
        check(ChiribanaNative.dashboardSnapshot().getJSONObject("system.info").getInt("apiVersion") == 1)
        check(!ChiribanaNative.metricsSummary().getBoolean("enabled"))
        val sample = ChiribanaRequests.ContractSample(emptyList(), JSONObject())
        check(sample.check(id,"status","get").valid)
        check(!ChiribanaRequests.ContractSample(emptyList()).toJson().has("data"))
        check(ChiribanaRequests.ContractSample(data = JSONObject.NULL).toJson().has("data"))
        val spec = ChiribanaTyped.ScheduleSpec(id,"status","get",60,null,null,0)
        check(!ChiribanaRequests.scheduleJson(spec).has("everySec"))
        val plan = ChiribanaRequests.createSchedule(spec).id
        check(ChiribanaTyped.pauseSchedule(plan).schedule == plan)
        check(ChiribanaNative.tickSchedules().getJSONArray("started").length() == 0)
        ChiribanaNative.removeSchedule(plan)
        check(ChiribanaNative.servicePlan(id).getBoolean("valid"))
        check(ChiribanaNative.serviceHealth(id).getBoolean("reachable"))
        check(ChiribanaNative.diagnostics().getInt("modules") == 1)
        check(!ChiribanaNative.emitEvent(id, "$id:undeclared", "{}"))
        val error = runCatching { ChiribanaNative.configSnapshot(id) }.exceptionOrNull()
        check(error is ChiribanaNative.ApiFailure && error.code == "invalid_config")
        val stale = runCatching {
            ChiribanaNative.commitConfig(id, JSONObject().put("module", "other"), JSONObject())
        }.exceptionOrNull()
        check(stale is ChiribanaNative.ApiFailure && stale.code == "invalid_arguments")
        val rev = ChiribanaNative.storageInfo(id).getLong("revision")
        ChiribanaNative.storagePut(id, "kotlin.sample", "a:b", rev)
        check(ChiribanaNative.storageGet(id,"kotlin.sample").getString("value") == "a:b")
        ChiribanaNative.storageRemove(id, "kotlin.sample", rev + 1)
        check(ChiribanaTyped.storagePut(id, "nullable.sample", null).changed)
        check(ChiribanaTyped.storageGet(id,"nullable.sample").value === JSONObject.NULL)
        check(ChiribanaNative.storageGet(id,"nullable.sample").isNull("value"))
        check(ChiribanaTyped.storageRemove(id, "nullable.sample").changed)
        check(ChiribanaTyped.appendLog(id, "info", "SDK smoke").seq > 0)
        check(ChiribanaTyped.queryLogs(id).entries.isNotEmpty())
        check(ChiribanaNative.exportLogs(id).getString("jsonl").contains("SDK smoke"))
        check(ChiribanaNative.queryLogs(id).getJSONArray("entries").length() > 0)
        val filter = JSONObject().put("modules", org.json.JSONArray().put(id)).put("contains", "SDK smoke")
        check(ChiribanaNative.searchLogs(filter).getJSONArray("entries").getJSONObject(0).getString("module") == id)
        check(ChiribanaNative.textLog("三".repeat(15000)).getBoolean("truncated"))
        val foreign = ChiribanaNative.backupEnvelope("other", JSONObject())
        check(runCatching { ChiribanaNative.unwrapBackup(id, foreign.toString()) }.isFailure)
        fun invalidRequest(run: () -> Any) {
            val err = runCatching { run() }.exceptionOrNull()
            check(err is ChiribanaNative.ApiFailure && err.code == "invalid_arguments")
        }
        invalidRequest { ChiribanaRequests.ContractSample().toJson() }
        invalidRequest { ChiribanaRequests.scheduleJson(spec.copy(everySec = 9)) }
        invalidRequest { ChiribanaRequests.scheduleJson(spec.copy(afterTask = 0)) }
        invalidRequest { ChiribanaRequests.LogQuery(id,limit=257).query() }
        val query = ChiribanaRequests.LogQuery(id,limit=1)
        val first = query.query()
        val second = checkNotNull(first.nextRequest()).query()
        check(second.data.single().seq > first.data.single().seq)
        val exported = query.export()
        check(exported.checkpoint.since == first.checkpoint.since)
        check(checkNotNull(exported.nextRequest()).export().data.isNotEmpty())
        val search = ChiribanaRequests.LogFilter(listOf(id),contains="SDK smoke",limit=1)
        invalidRequest { search.copy(modules=listOf(id,id)).toJson() }
        invalidRequest { search.copy(contains="三".repeat(86)).toJson() }
        invalidRequest { search.copy(cursors=mapOf("other" to 0L)).toJson() }
        val end = search.search()
        check(end.data.single().module == id && end.nextRequest() == null)
        check(end.checkpoint.search().data.isEmpty())
        val pair = search.copy(modules=listOf("one","two"), cursors=mapOf("one" to 4L))
        val row = end.data.single().copy(module="two",seq=7)
        val valid = ChiribanaTyped.LogSearch(listOf(row),JSONObject("""{"one":4,"two":7}"""),listOf("two"),true)
        val next = checkNotNull(pair.page(valid).nextRequest())
        check(next.cursors == mapOf("one" to 4L,"two" to 7L))
        malformed { pair.page(valid.copy(entries=emptyList())) }
        malformed { pair.page(valid.copy(cursors=JSONObject("""{"one":3,"two":7}"""))) }
        malformed { pair.page(valid.copy(cursors=JSONObject("""{"one":4,"two":"7"}"""))) }
        println("Kotlin request checks passed")
        val task = ChiribanaNative.startTask(id, "status", "get").getLong("id")
        repeat(40) {
            if (ChiribanaNative.task(task).getString("state") == "succeeded") {
                check(ChiribanaTyped.task(task).progress == 100L)
                println("Kotlin SDK passed")
                return
            }
            Thread.sleep(100)
        }
        error("Task did not complete")
    }
}

/** A minimal process for exercising the real CLI transport without any framework service. */
object StatusSmoke {
    @JvmStatic
    fun main(args: Array<String>) {
        check(args.contentEquals(arrayOf("status","get")))
        ChiribanaNative.finishProvider(ChiribanaNative.success(JSONObject().put("healthy", true)))
    }
}
