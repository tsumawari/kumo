package dev.kumo.mobile.core

/**
 * JNI interface to the Rust `kumo-core` native library (`libkumo_core.so`).
 * All payloads are JSON envelopes: `{"ok": true, "data": ...}` or `{"ok": false, "error": "..."}`.
 */
object KumoCoreNative {
    @Volatile
    private var loaded = false

    fun ensureLoaded() {
        if (!loaded) {
            synchronized(this) {
                if (!loaded) {
                    System.loadLibrary("kumo_core")
                    nativeInitLogger()
                    loaded = true
                }
            }
        }
    }

    fun interface TokenStreamCallback {
        fun onToken(delta: String)
    }

    fun interface EventsWsCallback {
        fun onEventFrame(payloadJson: String)
    }

    @JvmStatic external fun nativeInitLogger()
    @JvmStatic external fun nativeCheckHealth(backendUrl: String): String
    @JvmStatic external fun nativeLoadWorkspace(backendUrl: String): String
    @JvmStatic external fun nativeProjectSchedule(reqJson: String): String
    @JvmStatic external fun nativeAcceptProposal(reqJson: String): String
    @JvmStatic external fun nativeUpdateWeights(reqJson: String): String
    @JvmStatic external fun nativeResetWeights(reqJson: String): String
    @JvmStatic external fun nativeSaveProfileSettings(reqJson: String): String
    @JvmStatic external fun nativeExtractPdfBytes(fileName: String, bytes: ByteArray): String
    @JvmStatic external fun nativeBuildSystemPrompt(reqJson: String): String
    @JvmStatic external fun nativeExecuteTool(reqJson: String): String
    @JvmStatic external fun nativeParseInlineTools(rawText: String): String
    @JvmStatic external fun nativeRunChatTurn(reqJson: String, callback: TokenStreamCallback?): String
    @JvmStatic external fun nativeGgufStatus(): String
    @JvmStatic external fun nativeGgufLoad(cfgJson: String): String
    @JvmStatic external fun nativeGgufUnload(): String
    @JvmStatic external fun nativeStartEventsWs(backendUrl: String, callback: EventsWsCallback)
    @JvmStatic external fun nativeStopEventsWs()
}
