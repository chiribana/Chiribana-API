package org.chiribana.api.native

import android.os.IBinder
import android.util.Log
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit

/**
 * Generic helpers for native Android modules that expose Chiribana API providers.
 * Module-specific configuration and business methods stay in the module.
 */
object ChiribanaNative {
    private const val TAG = "ChiribanaNative"
    private const val DEFAULT_API_BINARY = "/data/adb/modules/chiribana_api/bin/chiribana-api"

    /** Final step of a dedicated one-shot app_process main only. Never call in an app or service. */
    @JvmStatic
    fun finishProvider(envelope: String): Nothing {
        System.out.println(envelope)
        System.out.flush()
        kotlin.system.exitProcess(if (System.out.checkError()) 1 else 0)
    }

    @JvmStatic
    fun success(data: Any?): String =
        JSONObject()
            .put("apiVersion", 1)
            .put("ok", true)
            .put("data", data ?: JSONObject.NULL)
            .toString()

    @JvmStatic
    fun successWithEvent(data: Any?, name: String, payload: JSONObject): String {
        val event = JSONObject().put("event", name).put("payload", payload)
        return JSONObject(success(data)).put("events", org.json.JSONArray().put(event)).toString()
    }

    @JvmStatic
    fun error(code: String, message: String): String =
        JSONObject()
            .put("apiVersion", 1)
            .put("ok", false)
            .put("error", JSONObject().put("code", code).put("message", message))
            .toString()


    @JvmStatic
    fun versionMatches(actual: Int, expected: Int): Boolean = actual == expected

    @JvmStatic
    fun readText(file: File): String = file.readText()

    @JvmStatic
    fun atomicWrite(file: File, text: String): Boolean = try {
        val temp = File(file.parentFile, file.name + ".tmp")
        temp.writeText(text)
        if (!temp.renameTo(file)) {
            temp.delete()
            false
        } else {
            true
        }
    } catch (cause: Throwable) {
        Log.w(TAG, "Failed to write ${file.absolutePath}", cause)
        false
    }

    @JvmStatic
    fun backupEnvelope(moduleId: String, payload: Any?): JSONObject =
        JSONObject()
            .put("format", 1)
            .put("module", moduleId)
            .put("payload", payload ?: JSONObject.NULL)

    @JvmStatic
    fun unwrapBackup(moduleId: String, raw: String): String {
        val value = JSONObject(raw)
        if (!value.has("payload") && !(value.has("module") && value.has("format"))) return raw
        if (!value.has("format") && !value.has("module")) return raw
        require(value.opt("format") == 1 && value.opt("module") == moduleId) { "Unexpected backup format or module" }
        return requireNotNull(value.optJSONObject("payload")) { "Expected backup object" }.toString()
    }

    @JvmStatic
    fun getService(name: String): IBinder? = try {
        val manager = Class.forName("android.os.ServiceManager")
        manager.getMethod("getService", String::class.java)
            .invoke(null, name) as? IBinder
    } catch (cause: Throwable) {
        Log.w(TAG, "Failed to get binder service $name", cause)
        null
    }

    @JvmStatic
    fun publishService(name: String, binder: IBinder): Boolean = try {
        val manager = Class.forName("android.os.ServiceManager")
        manager.getMethod(
            "addService",
            String::class.java,
            IBinder::class.java,
        ).invoke(null, name, binder)
        true
    } catch (cause: Throwable) {
        Log.w(TAG, "Failed to publish binder service $name", cause)
        false
    }

    class ApiFailure(val code: String, message: String) : Exception(message)

    private fun invalidReply(): Nothing =
        throw ApiFailure("invalid_api_response", "Expected API v1 envelope")

    internal fun decodeError(error: JSONObject): ApiFailure {
        val code = (error.opt("code") as? String)?.takeIf { it.isNotBlank() } ?: invalidReply()
        return ApiFailure(code, error.opt("message") as? String ?: invalidReply())
    }

    internal fun parseResponse(raw: String): JSONObject {
        val reply = try {
            val parser = org.json.JSONTokener(raw)
            val value = parser.nextValue() as? JSONObject ?: invalidReply()
            if (parser.nextClean() != '\u0000') invalidReply()
            value
        } catch (_: org.json.JSONException) {
            invalidReply()
        }
        if (reply.opt("apiVersion") != 1) invalidReply()
        val ok = reply.opt("ok") as? Boolean ?: invalidReply()
        if (!ok) {
            if (reply.has("data")) invalidReply()
            throw decodeError(reply.optJSONObject("error") ?: invalidReply())
        }
        if (reply.has("error")) invalidReply()
        return reply.optJSONObject("data") ?: invalidReply()
    }

    // Run on a background thread. Only fixed methods are exposed by the SDK.
    private fun call(vararg args: String, timeoutSeconds: Long = 65): JSONObject {
        val binary = System.getenv("CHIRIBANA_API_BINARY") ?: DEFAULT_API_BINARY
        val process = try {
            ProcessBuilder(listOf(binary) + args)
                .redirectError(ProcessBuilder.Redirect.to(File("/dev/null")))
                .start()
        } catch (_: java.io.IOException) {
            throw ApiFailure("api_unavailable", "Cannot start API process")
        }
        val reader = FutureTask {
            process.inputStream.use { input ->
                val out = ByteArrayOutputStream()
                val buffer = ByteArray(8192)
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    if (out.size() + count > 1024 * 1024) {
                        throw ApiFailure("response_too_large", "API response exceeded 1 MiB")
                    }
                    out.write(buffer, 0, count)
                }
                out.toString("UTF-8")
            }
        }
        try {
            process.outputStream.close()
            Thread(reader, "Chiribana response").apply { isDaemon = true }.start()
            if (!process.waitFor(timeoutSeconds, TimeUnit.SECONDS)) {
                throw ApiFailure("api_timeout", "API call timed out")
            }
            val raw = reader.get(1, TimeUnit.SECONDS)
            if (process.exitValue() != 0) throw ApiFailure("api_call_failed", "API process failed")
            return parseResponse(raw)
        } catch (error: java.util.concurrent.ExecutionException) {
            throw (error.cause as? ApiFailure ?: ApiFailure("api_call_failed", "Cannot read API response"))
        } catch (_: java.util.concurrent.TimeoutException) {
            throw ApiFailure("api_timeout", "Reading API response timed out")
        } catch (_: java.io.IOException) {
            throw ApiFailure("api_call_failed", "API communication failed")
        } finally {
            if (process.isAlive) process.destroyForcibly()
            reader.cancel(true)
        }
    }

    private fun encodeJsonValue(value: Any?): String {
        val wrapped = org.json.JSONArray().put(value ?: JSONObject.NULL).toString()
        return wrapped.drop(1).dropLast(1)
    }

    @JvmStatic
    fun textLog(value: String): JSONObject {
        val raw = value.toByteArray(Charsets.UTF_8)
        var start = maxOf(0, raw.size - 32768)
        while (start < raw.size && raw[start].toInt() and 0xc0 == 0x80) start++
        return JSONObject().put("size", raw.size).put("lines", value.count { it == '\n' } + 1)
            .put("truncated", start > 0).put("value", String(raw, start, raw.size - start, Charsets.UTF_8))
    }

    // BEGIN GENERATED COMMANDS
    @JvmStatic
    fun permissionsAudit(): JSONObject =
        call("permissions.audit")

    @JvmStatic
    fun permissionsCheck(caller: String, capability: String, method: String): JSONObject =
        call("permissions.check", caller, capability, method)

    @JvmStatic
    fun versionsResolve(capability: String, method: String, range: String): JSONObject =
        call("versions.resolve", capability, method, range)

    @JvmStatic
    fun dependenciesGraph(): JSONObject =
        call("dependencies.graph")

    @JvmStatic
    fun contractsList(): JSONObject =
        call("contracts.list")

    @JvmStatic
    fun contractsDiff(baseline: JSONObject): JSONObject =
        call("contracts.diff", baseline.toString())

    @JvmStatic
    fun contractsCheck(module: String, capability: String, method: String, sample: JSONObject): JSONObject =
        call("contracts.check", module, capability, method, sample.toString())

    @JvmStatic
    fun governanceReport(): JSONObject =
        call("governance.report")

    @JvmStatic
    fun commandsList(): JSONObject =
        call("commands.list")

    @JvmStatic
    fun storageInfo(module: String): JSONObject =
        call("storage.info", module)

    @JvmStatic
    fun storageGet(module: String, key: String): JSONObject =
        call("storage.get", module, key)

    @JvmStatic
    fun storagePut(module: String, key: String, value: Any?, revision: Long? = null): JSONObject =
        call(*listOfNotNull("storage.put", module, key, encodeJsonValue(value), revision?.toString()).toTypedArray())

    @JvmStatic
    fun storageRemove(module: String, key: String, revision: Long? = null): JSONObject =
        call(*listOfNotNull("storage.remove", module, key, revision?.toString()).toTypedArray())

    @JvmStatic
    fun appendLog(module: String, level: String, message: String, fields: JSONObject = JSONObject()): JSONObject =
        call("logs.append", module, level, message, fields.toString())

    @JvmStatic
    fun queryLogs(module: String, minimum: String = "debug", since: Long = 0, limit: Int = 100): JSONObject =
        call("logs.query", module, minimum, since.toString(), limit.toString())

    @JvmStatic
    fun exportLogs(module: String, minimum: String = "debug", since: Long = 0, limit: Int = 100): JSONObject =
        call("logs.export", module, minimum, since.toString(), limit.toString())

    @JvmStatic
    fun searchLogs(filter: JSONObject): JSONObject =
        call("logs.search", filter.toString())

    @JvmStatic
    fun tailLogs(module: String, limit: Int = 80): JSONObject =
        call("logs.tail", module, limit.toString())

    @JvmStatic
    fun createBackup(module: String, vararg fields: String): JSONObject =
        call("backup.create", module, *fields)

    @JvmStatic
    fun verifyBackup(module: String, archive: JSONObject): JSONObject =
        call("backup.verify", module, archive.toString())

    @JvmStatic
    fun previewBackup(module: String, archive: JSONObject, vararg fields: String): JSONObject =
        call("backup.preview", module, archive.toString(), *fields)

    @JvmStatic
    fun applyBackup(module: String, archive: JSONObject, snapshot: JSONObject, vararg fields: String): JSONObject =
        call("backup.apply", module, archive.toString(), snapshot.toString(), *fields, timeoutSeconds = 180)

    @JvmStatic
    fun dashboardSnapshot(): JSONObject =
        call("dashboard.snapshot")

    @JvmStatic
    fun dashboardRuntime(): JSONObject =
        call("dashboard.runtime")

    @JvmStatic
    fun diagnostics(): JSONObject =
        call("diagnostics.summary")

    @JvmStatic
    fun servicePlan(module: String? = null): JSONObject =
        call(*listOfNotNull("services.plan", module).toTypedArray())

    @JvmStatic
    fun metricsSummary(): JSONObject =
        call("metrics.summary")

    @JvmStatic
    fun metricsTrend(): JSONObject =
        call("metrics.trend")

    @JvmStatic
    fun metricsEnable(): JSONObject =
        call("metrics.enable")

    @JvmStatic
    fun metricsDisable(): JSONObject =
        call("metrics.disable")

    @JvmStatic
    fun clearMetrics(): JSONObject =
        call("metrics.clear")

    @JvmStatic
    fun createSchedule(spec: JSONObject): JSONObject =
        call("scheduler.create", spec.toString())

    @JvmStatic
    fun schedules(): JSONObject =
        call("scheduler.list")

    @JvmStatic
    fun pauseSchedule(id: Long): JSONObject =
        call("scheduler.pause", id.toString())

    @JvmStatic
    fun resumeSchedule(id: Long): JSONObject =
        call("scheduler.resume", id.toString())

    @JvmStatic
    fun removeSchedule(id: Long): JSONObject =
        call("scheduler.remove", id.toString())

    @JvmStatic
    fun tickSchedules(): JSONObject =
        call("scheduler.tick")

    @JvmStatic
    fun runSchedules(seconds: Long): JSONObject =
        call("scheduler.run", seconds.toString(), timeoutSeconds = 365)

    @JvmStatic
    fun configSnapshot(module: String): JSONObject =
        call("config.snapshot", module)

    @JvmStatic
    fun commitConfig(module: String, snapshot: JSONObject, changes: JSONObject): JSONObject {
        validateSnapshot(module, snapshot)
        return call("config.commit", module, snapshot.toString(), changes.toString(), timeoutSeconds = 180)
    }

    @JvmStatic
    fun validateConfig(module: String, changes: JSONObject): JSONObject =
        call("config.validate", module, changes.toString())

    @JvmStatic
    fun configTransaction(module: String, changes: JSONObject, revision: Long? = null): JSONObject =
        call(*listOfNotNull("config.transaction", module, changes.toString(), revision?.toString()).toTypedArray(), timeoutSeconds = 180)

    @JvmStatic
    fun migrateConfig(module: String, version: Long, changes: JSONObject): JSONObject =
        call("config.migrate", module, version.toString(), changes.toString())

    @JvmStatic
    fun configHistory(module: String): JSONObject =
        call("config.history", module)

    @JvmStatic
    fun rollbackConfig(module: String, revision: Long): JSONObject =
        call("config.rollback", module, revision.toString(), timeoutSeconds = 180)

    @JvmStatic
    fun startTask(module: String, capability: String, method: String): JSONObject =
        call("tasks.start", module, capability, method)

    @JvmStatic
    fun listTasks(): JSONObject =
        call("tasks.list")

    @JvmStatic
    fun task(id: Long): JSONObject =
        call("tasks.get", id.toString())

    @JvmStatic
    fun cancelTask(id: Long): JSONObject =
        call("tasks.cancel", id.toString())

    @JvmStatic
    fun eventQueue(since: Long = 0, event: String = "*", status: String? = null): JSONObject =
        call(*listOfNotNull("events.queue", since.toString(), event, status).toTypedArray())

    @JvmStatic
    fun eventSummary(): JSONObject =
        call("events.summary")

    @JvmStatic
    fun eventSubscriptions(): JSONObject =
        call("events.subscriptions")

    @JvmStatic
    fun deadEvents(event: String? = null): JSONObject =
        call(*listOfNotNull("events.dead", event).toTypedArray())

    @JvmStatic
    fun acknowledgeEvent(seq: Long): JSONObject =
        call("events.ack", seq.toString())

    @JvmStatic
    fun retryEvent(seq: Long): JSONObject =
        call("events.retry", seq.toString())

    @JvmStatic
    fun retryDeadEvent(seq: Long): JSONObject =
        call("events.retryDead", seq.toString())

    @JvmStatic
    fun listModules(): JSONObject =
        call("modules.list")

    @JvmStatic
    fun getModule(module: String): JSONObject =
        call("modules.get", module)

    @JvmStatic
    fun listGroups(): JSONObject =
        call("groups.list")

    @JvmStatic
    fun getGroup(group: String): JSONObject =
        call("groups.get", group)

    @JvmStatic
    fun listServices(): JSONObject =
        call("services.list")

    @JvmStatic
    fun getServiceInfo(module: String): JSONObject =
        call("services.get", module)

    @JvmStatic
    fun providerHealth(capability: String? = null): JSONObject =
        call(*listOfNotNull("providers.health", capability).toTypedArray())

    @JvmStatic
    fun eventPage(filter: JSONObject): JSONObject =
        call("events.page", filter.toString())

    @JvmStatic
    fun taskPage(filter: JSONObject): JSONObject =
        call("tasks.page", filter.toString())

    @JvmStatic
    fun getMenu(group: String, page: String? = null): JSONObject =
        call(*listOfNotNull("menu.get", group, page).toTypedArray())

    @JvmStatic
    fun listApps(module: String): JSONObject =
        call("apps.list", module)

    @JvmStatic
    fun appDetail(module: String, packageName: String): JSONObject =
        call("apps.detail", module, packageName)

    @JvmStatic
    fun moduleStatus(module: String): JSONObject =
        call("status.get", module)

    @JvmStatic
    fun readLogs(module: String, vararg extra: String): JSONObject =
        call("logs.read", module, *extra)

    @JvmStatic
    fun exportBackup(module: String, vararg extra: String): JSONObject =
        call("backup.export", module, *extra)

    @JvmStatic
    fun checkUpdate(module: String): JSONObject =
        call("update.check", module)

    @JvmStatic
    fun listHooks(): JSONObject =
        call("hooks.list")
    // END GENERATED COMMANDS

    @JvmStatic
    fun setMetricsEnabled(enabled: Boolean): JSONObject =
        if (enabled) metricsEnable() else metricsDisable()

    @JvmStatic
    fun serviceHealth(module: String): JSONObject = call("services.health", module)

    @JvmStatic
    fun reportProgress(percent: Int) {
        val id = System.getenv("CHIRIBANA_TASK_ID")?.toLongOrNull()
            ?: throw ApiFailure("not_a_task", "Task id unavailable")
        call("tasks.progress", id.toString(), percent.toString())
    }

    private fun validateSnapshot(module: String, snapshot: JSONObject) {
        if (snapshot.opt("module") != module) {
            throw ApiFailure("invalid_arguments", "Expected matching snapshot")
        }
    }

    @JvmStatic
    fun emitEvent(
        moduleId: String,
        event: String,
        payload: String,
        idempotencyKey: String? = null,
    ): Boolean = try {
        val args = mutableListOf("events.emit", moduleId, event, payload)
        if (!idempotencyKey.isNullOrBlank()) args.add(idempotencyKey)
        call(*args.toTypedArray(), timeoutSeconds = 2)
        true
    } catch (cause: Exception) {
        if (cause is InterruptedException) Thread.currentThread().interrupt()
        // Also works in a standalone Android VM without framework logging natives.
        if (cause !is ApiFailure) System.err.println("$TAG event submission failed: ${cause.javaClass.simpleName}")
        false
    }
}
