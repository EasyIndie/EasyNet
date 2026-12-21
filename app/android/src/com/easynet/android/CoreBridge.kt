package com.easynet.android

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** JSON/JNI wrapper around the Rust `easynet_core` library. */
object CoreBridge {
    init {
        System.loadLibrary("easynet_core")
    }

    private const val TAG = "EasyNetBridge"
    private const val ANDROID_KEYSTORE = "AndroidKeyStore"
    private const val WRAP_KEY_ALIAS = "easynet.state.wrap.v1"
    private const val SECRET_PREFS = "easynet_secure_state"
    private const val SECRET_PREF_KEY = "wrapped_master_key_v1"

    @Volatile
    private var secretKeyReady = false

    interface EventListener {
        fun onEvent(text: String)
    }

    @JvmStatic
    private external fun nativeCall(method: String, argsJson: String, stateDir: String): String

    @JvmStatic
    private external fun nativeCallWithEvents(
        method: String,
        argsJson: String,
        stateDir: String,
        listener: EventListener,
    ): String

    @JvmStatic
    private external fun nativeSetSecretKey(key: ByteArray): Boolean

    @Synchronized
    fun initialize(context: Context, stateDir: String) {
        if (secretKeyReady) return
        try {
            val masterKey = loadOrCreateMasterKey(context.applicationContext)
            if (!nativeSetSecretKey(masterKey)) {
                throw IllegalStateException("native secret key rejected")
            }
            secretKeyReady = true
            runCatching { call("state.migrate_secrets", emptyMap<String, Any?>(), stateDir) }
        } catch (error: Throwable) {
            Log.e(TAG, "secret storage unavailable: ${error.message}")
        }
    }

    private fun loadOrCreateMasterKey(context: Context): ByteArray {
        val keyStore = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
        val wrapKey = (keyStore.getKey(WRAP_KEY_ALIAS, null) as? SecretKey)
            ?: KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE).run {
                init(
                    KeyGenParameterSpec.Builder(
                        WRAP_KEY_ALIAS,
                        KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
                    )
                        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                        .setKeySize(256)
                        .setRandomizedEncryptionRequired(true)
                        .build(),
                )
                generateKey()
            }
        val prefs = context.getSharedPreferences(SECRET_PREFS, Context.MODE_PRIVATE)
        val stored = prefs.getString(SECRET_PREF_KEY, null)
        if (stored != null) {
            val master = decryptStored(wrapKey, stored)
            if (master.size != 32) throw IllegalStateException("invalid stored master key")
            return master
        }
        val master = ByteArray(32)
        SecureRandom().nextBytes(master)
        val saved = prefs.edit().putString(SECRET_PREF_KEY, encryptStored(wrapKey, master)).commit()
        if (!saved) throw IllegalStateException("cannot persist wrapped master key")
        return master
    }

    private fun encryptStored(key: SecretKey, plain: ByteArray): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val iv = cipher.iv
        val encrypted = cipher.doFinal(plain)
        return Base64.encodeToString(iv, Base64.NO_WRAP) + ":" +
            Base64.encodeToString(encrypted, Base64.NO_WRAP)
    }

    private fun decryptStored(key: SecretKey, stored: String): ByteArray {
        val parts = stored.split(":", limit = 2)
        if (parts.size != 2) throw IllegalStateException("malformed wrapped master key")
        val iv = Base64.decode(parts[0], Base64.NO_WRAP)
        val encrypted = Base64.decode(parts[1], Base64.NO_WRAP)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, iv))
        return cipher.doFinal(encrypted)
    }

    fun callWithEvents(
        method: String,
        args: Any?,
        stateDir: String,
        onEvent: (String) -> Unit,
    ): JSONObject {
        val argsJson = toJsonObject(args as? Map<*, *> ?: emptyMap<String, Any?>()).toString()
        val response = JSONObject(
            nativeCallWithEvents(
                method,
                argsJson,
                stateDir,
                object : EventListener {
                    override fun onEvent(text: String) {
                        onEvent(text)
                    }
                },
            ),
        )
        if (!response.optBoolean("ok", false)) {
            throw RuntimeException(response.optString("error", "unknown core error"))
        }
        return response.optJSONObject("result") ?: JSONObject()
    }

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
