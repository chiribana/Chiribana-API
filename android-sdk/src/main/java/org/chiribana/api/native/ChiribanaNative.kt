package org.chiribana.api.native

import android.os.IBinder
import android.util.Log
import org.json.JSONObject
import java.io.File
import java.util.concurrent.TimeUnit

/**
 * Generic helpers for native Android modules that expose Chiribana API providers.
 * Module-specific configuration and business methods stay in the module.
 */
object ChiribanaNative {
    private const val TAG = "ChiribanaNative"
    private const val DEFAULT_API_BINARY = "/data/adb/modules/chiribana_api/bin/chiribana-api"

    @JvmStatic
    fun success(data: Any?): String =
        JSONObject()
            .put("apiVersion", 1)
            .put("ok", true)
            .put("data", data ?: JSONObject.NULL)
            .toString()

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
        val payload = value.optJSONObject("payload")
        if (payload == null) return raw
        val source = value.optString("module")
        if (source.isNotEmpty() && source != moduleId) return raw
        return payload.toString()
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

    @JvmStatic
    fun emitEvent(
        moduleId: String,
        event: String,
        payload: String,
        idempotencyKey: String? = null,
    ): Boolean {
        return try {
            val binary = File(System.getenv("CHIRIBANA_API_BINARY") ?: DEFAULT_API_BINARY)
            if (!binary.exists() || !binary.canExecute()) return false
            val arguments = mutableListOf(
                binary.absolutePath,
                "events.emit",
                moduleId,
                event,
                payload,
            )
            if (!idempotencyKey.isNullOrBlank()) {
                arguments.add(idempotencyKey)
            }
            val process = ProcessBuilder(arguments).redirectErrorStream(true).start()
            if (!process.waitFor(2, TimeUnit.SECONDS)) {
                process.destroy()
                false
            } else {
                process.exitValue() == 0
            }
        } catch (cause: Throwable) {
            Log.w(TAG, "Failed to emit $moduleId:$event", cause)
            false
        }
    }
}
