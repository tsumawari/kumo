package dev.kumo.mobile.core

import android.content.Context
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

class SettingsStore(context: Context) {
    private val prefs = context.getSharedPreferences("kumo_mobile_prefs", Context.MODE_PRIVATE)
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }

    fun load(): MobileSettings {
        val raw = prefs.getString(KEY_SETTINGS, null) ?: return MobileSettings()
        return runCatching { json.decodeFromString<MobileSettings>(raw) }
            .getOrDefault(MobileSettings())
    }

    fun save(settings: MobileSettings) {
        prefs.edit().putString(KEY_SETTINGS, json.encodeToString(settings)).apply()
    }

    companion object {
        private const val KEY_SETTINGS = "mobile_settings_json"
    }
}
