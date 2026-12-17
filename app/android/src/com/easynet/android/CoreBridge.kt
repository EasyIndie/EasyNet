package com.easynet.android

import org.json.JSONArray
import org.json.JSONObject

/** JSON/JNI wrapper around the Rust `easynet_core` library. */
object CoreBridge {
    init {
        System.loadLibrary("easynet_core")
    }

    @JvmStatic
    private external fun nativeCall(method: String, argsJson: String, stateDir: String): String

    fun call(method: String, args: Any?, stateDir: String): JSONObject {
        val argsJson = toJsonObject(args as? Map<*, *> ?: emptyMap<String, Any?>()).toString()
        val response = JSONObject(nativeCall(method, argsJson, stateDir))
        if (!response.optBoolean("ok", false)) {
            throw RuntimeException(response.optString("error", "unknown core error"))
        }
        return response.optJSONObject("result") ?: JSONObject()
    }

    private fun toJsonObject(map: Map<*, *>): JSONObject {
        val obj = JSONObject()
        for ((key, value) in map) {
            if (key == null) continue
            obj.put(key.toString(), toJsonValue(value))
        }
        return obj
    }

    private fun toJsonValue(value: Any?): Any =
        when (value) {
            null -> JSONObject.NULL
            is Map<*, *> -> toJsonObject(value)
            is Iterable<*> -> JSONArray().also { array -> value.forEach { array.put(toJsonValue(it)) } }
            is Boolean, is Number, is String -> value
            else -> value.toString()
        }

    fun fromJson(value: Any?): Any? =
        when (value) {
            null, JSONObject.NULL -> null
            is JSONObject -> {
                val map = LinkedHashMap<String, Any?>()
                for (key in value.keys()) map[key] = fromJson(value.get(key))
                map
            }
            is JSONArray -> (0 until value.length()).map { fromJson(value.get(it)) }
            else -> value
        }
}
