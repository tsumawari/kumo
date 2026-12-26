package dev.kumo.mobile.llm

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import kotlin.coroutines.coroutineContext

/** Runtime backends supported by Kumo Android. */
enum class ModelFormat { LITERT_LM, GGUF }

/** A single downloadable model offered in the built-in catalog. */
data class ModelCatalogEntry(
    val id: String,
    val displayName: String,
    val format: ModelFormat,
    val fileName: String,
    val downloadUrl: String,
    val approxSizeMb: Int,
    val summary: String
)

/** Curated Gemma 4 Q4 models: two LiteRT-LM builds and two GGUF builds. */
val RECOMMENDED_MODELS: List<ModelCatalogEntry> = listOf(
    ModelCatalogEntry(
        id = "gemma-4-e2b-it-litertlm-q4",
        displayName = "Gemma 4 E2B Instruct (LiteRT-LM Q4)",
        format = ModelFormat.LITERT_LM,
        fileName = "gemma-4-E2B-it.litertlm",
        downloadUrl = "https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/resolve/main/gemma-4-E2B-it.litertlm",
        approxSizeMb = 1400,
        summary = "Fastest option: mobile GPU delegate, roughly 45-52 tok/s on flagship devices."
    ),
    ModelCatalogEntry(
        id = "gemma-4-e4b-it-litertlm-q4",
        displayName = "Gemma 4 E4B Instruct (LiteRT-LM Q4)",
        format = ModelFormat.LITERT_LM,
        fileName = "gemma-4-E4B-it.litertlm",
        downloadUrl = "https://huggingface.co/litert-community/gemma-4-E4B-it-litert-lm/resolve/main/gemma-4-E4B-it.litertlm",
        approxSizeMb = 2600,
        summary = "Higher reasoning quality on the mobile GPU delegate, roughly 30-40 tok/s."
    ),
    ModelCatalogEntry(
        id = "gemma-4-e2b-it-gguf-q4-k-m",
        displayName = "Gemma 4 E2B Instruct (GGUF Q4_K_M)",
        format = ModelFormat.GGUF,
        fileName = "gemma-4-E2B-it-Q4_K_M.gguf",
        downloadUrl = "https://huggingface.co/unsloth/gemma-4-E2B-it-GGUF/resolve/main/gemma-4-E2B-it-Q4_K_M.gguf",
        approxSizeMb = 1500,
        summary = "Q4_K_M GGUF for the Rust llama-cpp-2 backend; CPU/NPU friendly."
    ),
    ModelCatalogEntry(
        id = "gemma-4-e4b-it-gguf-q4-k-m",
        displayName = "Gemma 4 E4B Instruct (GGUF Q4_K_M)",
        format = ModelFormat.GGUF,
        fileName = "gemma-4-E4B-it-Q4_K_M.gguf",
        downloadUrl = "https://huggingface.co/unsloth/gemma-4-E4B-it-GGUF/resolve/main/gemma-4-E4B-it-Q4_K_M.gguf",
        approxSizeMb = 2700,
        summary = "Larger Q4_K_M GGUF for the Rust llama-cpp-2 backend, best quality per watt."
    )
)

/** Downloads, imports and deletes model files inside the app private storage. */
class ModelDownloader(private val context: Context) {

    /** Directory holding every model file, created on demand. */
    fun modelsDir(): File = File(context.filesDir, "models").apply { mkdirs() }

    /** Local `.litertlm` / `.gguf` files, newest first. */
    fun listLocalModels(): List<File> =
        modelsDir().listFiles { file ->
            file.isFile && (file.extension.equals("litertlm", true) || file.extension.equals("gguf", true))
        }?.sortedByDescending { it.lastModified() } ?: emptyList()

    /** Copies a user-picked file (SAF uri) into [modelsDir]. */
    suspend fun importFromUri(uri: Uri, fallbackName: String): Result<File> =
        withContext(Dispatchers.IO) {
            runCatching {
                val name = sanitizeName(queryDisplayName(uri) ?: fallbackName)
                val target = uniqueTarget(name)
                val part = File(target.parentFile, target.name + PART_SUFFIX)
                val input = context.contentResolver.openInputStream(uri)
                    ?: throw FileNotFoundException("Cannot open $uri")
                input.use { source ->
                    FileOutputStream(part).use { sink -> source.copyTo(sink) }
                }
                if (part.length() == 0L) {
                    part.delete()
                    throw IOException("Imported file is empty")
                }
                commit(part, target)
            }
        }

    /** Streams [entry] into [modelsDir], reporting progress and honouring cancellation. */
    suspend fun download(
        entry: ModelCatalogEntry,
        bearerToken: String? = null,
        onProgress: (downloadedBytes: Long, totalBytes: Long) -> Unit
    ): Result<File> = withContext(Dispatchers.IO) {
        runCatching {
            val target = File(modelsDir(), entry.fileName)
            if (target.length() > 0L) target else fetch(entry, bearerToken, onProgress, target)
        }
    }

    /** Deletes a model by absolute path, or by name relative to [modelsDir]. */
    fun deleteModel(path: String): Boolean {
        val dir = modelsDir()
        val candidate = File(path).let { if (it.isAbsolute) it else File(dir, path) }
        val base = runCatching { dir.canonicalFile }.getOrDefault(dir)
        val file = runCatching { candidate.canonicalFile }.getOrDefault(candidate)
        if (!file.absolutePath.startsWith(base.absolutePath + File.separator)) return false
        return runCatching { file.delete() }.getOrDefault(false)
    }

    private suspend fun fetch(
        entry: ModelCatalogEntry,
        bearerToken: String?,
        onProgress: (Long, Long) -> Unit,
        target: File
    ): File {
        val part = File(target.parentFile, target.name + PART_SUFFIX)
        part.delete()
        try {
            var url = URL(entry.downloadUrl)
            var redirects = 0
            while (true) {
                val connection = url.openConnection() as HttpURLConnection
                connection.instanceFollowRedirects = false
                connection.requestMethod = "GET"
                connection.connectTimeout = CONNECT_TIMEOUT_MS
                connection.readTimeout = READ_TIMEOUT_MS
                connection.setRequestProperty("Accept", "*/*")
                if (!bearerToken.isNullOrBlank()) {
                    connection.setRequestProperty("Authorization", "Bearer $bearerToken")
                }
                val code = try {
                    connection.connect()
                    connection.responseCode
                } catch (t: Throwable) {
                    connection.disconnect()
                    throw t
                }
                if (code in 300..399) {
                    val location = connection.getHeaderField("Location")
                    connection.disconnect()
                    if (location.isNullOrBlank() || ++redirects > MAX_REDIRECTS) {
                        throw IOException("Redirect loop or missing Location (HTTP $code)")
                    }
                    url = URL(url, location)
                    continue
                }
                if (code != HttpURLConnection.HTTP_OK && code != HttpURLConnection.HTTP_PARTIAL) {
                    connection.disconnect()
                    throw IOException("Download failed with HTTP $code")
                }
                return readBody(connection, part, target, onProgress)
            }
            @Suppress("UNREACHABLE_CODE") throw IOException("Unreachable")
        } catch (t: Throwable) {
            part.delete()
            throw t
        }
    }

    private suspend fun readBody(
        connection: HttpURLConnection,
        part: File,
        target: File,
        onProgress: (Long, Long) -> Unit
    ): File = try {
        val total = connection.contentLengthLong.coerceAtLeast(0L)
        var downloaded = 0L
        var lastReport = 0L
        FileOutputStream(part).use { sink ->
            connection.inputStream.use { source ->
                val buffer = ByteArray(BUFFER_SIZE)
                while (true) {
                    coroutineContext.ensureActive()
                    val read = source.read(buffer)
                    if (read < 0) break
                    sink.write(buffer, 0, read)
                    downloaded += read
                    if (downloaded - lastReport >= PROGRESS_STEP_BYTES) {
                        lastReport = downloaded
                        onProgress(downloaded, total)
                    }
                }
                sink.flush()
            }
        }
        onProgress(downloaded, if (total > 0L) total else downloaded)
        commit(part, target)
    } finally {
        connection.disconnect()
    }

    private fun commit(part: File, target: File): File {
        if (!part.renameTo(target)) {
            part.copyTo(target, overwrite = true)
            part.delete()
        }
        target.setLastModified(System.currentTimeMillis())
        return target
    }

    private fun queryDisplayName(uri: Uri): String? = runCatching {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
            val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
            if (cursor.moveToFirst() && index >= 0) cursor.getString(index) else null
        }
    }.getOrNull()

    private fun sanitizeName(raw: String): String {
        val cleaned = raw.substringAfterLast('/').map { if (it.isLetterOrDigit() || it == '.' || it == '-' || it == '_') it else '_' }
            .joinToString("").trim('.')
        return cleaned.ifBlank { "model.bin" }
    }

    private fun uniqueTarget(name: String): File {
        val dir = modelsDir()
        val base = name.substringBeforeLast('.', name)
        val ext = name.substringAfterLast('.', "")
        var index = 0
        while (true) {
            val candidate = if (index == 0) name else "$base-$index" + if (ext.isEmpty()) "" else ".$ext"
            val file = File(dir, candidate)
            if (!file.exists()) return file
            index++
        }
    }

    private companion object {
        const val PART_SUFFIX = ".part"
        const val CONNECT_TIMEOUT_MS = 30_000
        const val READ_TIMEOUT_MS = 60_000
        const val MAX_REDIRECTS = 5
        const val BUFFER_SIZE = 64 * 1024
        const val PROGRESS_STEP_BYTES = 256 * 1024
    }
}
