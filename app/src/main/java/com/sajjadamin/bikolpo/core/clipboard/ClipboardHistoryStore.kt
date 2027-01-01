package com.sajjadamin.bikolpo.core.clipboard

import android.content.ClipDescription
import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import com.google.gson.Gson
import com.google.gson.GsonBuilder
import com.google.gson.reflect.TypeToken
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileOutputStream
import java.util.UUID
import kotlin.math.max
import kotlin.math.roundToInt

enum class ClipType {
    TEXT,
    LINK,
    IMAGE
}

data class ClipboardItem(
    val id: String,
    val type: ClipType,
    val text: String = "",
    val imageFileName: String? = null,
    val mimeType: String? = null,
    val byteSize: Long = 0L,
    val createdAtMs: Long,
    val isPinned: Boolean = false
)

class ClipboardHistoryStore(
    filesDir: File,
    private val clock: () -> Long = { System.currentTimeMillis() }
) {
    private val lock = Any()
    private val historyFile = File(filesDir, HISTORY_FILENAME)
    private val tmpFile = File(filesDir, "$HISTORY_FILENAME.tmp")
    private val mediaDir = File(filesDir, MEDIA_DIR_NAME)
    private val gson: Gson = GsonBuilder().disableHtmlEscaping().create()
    private val listType = object : TypeToken<List<ClipboardItem>>() {}.type

    private val items = mutableListOf<ClipboardItem>()
    private var loaded = false

    fun getMediaDir(): File {
        if (!mediaDir.exists()) {
            mediaDir.mkdirs()
        }
        return mediaDir
    }

    fun resolveImageFile(item: ClipboardItem): File? {
        val fileName = item.imageFileName?.takeIf { it.isNotBlank() } ?: return null
        val safeName = File(fileName).name
        if (safeName != fileName) return null
        return File(getMediaDir(), safeName)
    }

    fun getItems(autoExpireEnabled: Boolean): List<ClipboardItem> = synchronized(lock) {
        ensureLoadedLocked()
        val changed = enforceLimitsLocked(autoExpireEnabled)
        if (changed) {
            saveLocked()
        }
        sortedCopyLocked()
    }

    fun reloadFromDisk(autoExpireEnabled: Boolean): List<ClipboardItem> = synchronized(lock) {
        loaded = false
        ensureLoadedLocked()
        val changed = enforceLimitsLocked(autoExpireEnabled)
        if (changed) {
            saveLocked()
        }
        sortedCopyLocked()
    }

    fun addTextClip(rawText: String, autoExpireEnabled: Boolean): ClipboardItem? = synchronized(lock) {
        if (rawText.isBlank()) return@synchronized null
        ensureLoadedLocked()
        enforceLimitsLocked(autoExpireEnabled)

        val trimmed = if (rawText.length > MAX_TEXT_LENGTH) {
            rawText.substring(0, MAX_TEXT_LENGTH)
        } else {
            rawText
        }
        val detectedType = detectClipType(trimmed)
        val now = clock()

        val existingIndex = items.indexOfFirst {
            (it.type == ClipType.TEXT || it.type == ClipType.LINK) && it.text == trimmed
        }
        val newItem = if (existingIndex >= 0) {
            val existing = items.removeAt(existingIndex)
            existing.copy(
                type = detectedType,
                text = trimmed,
                createdAtMs = now
            )
        } else {
            ClipboardItem(
                id = UUID.randomUUID().toString(),
                type = detectedType,
                text = trimmed,
                createdAtMs = now,
                isPinned = false
            )
        }

        items.add(0, newItem)
        enforceLimitsLocked(autoExpireEnabled)
        saveLocked()
        newItem
    }

    fun addImageClipRecord(
        imageFileName: String,
        mimeType: String,
        byteSize: Long,
        autoExpireEnabled: Boolean
    ): ClipboardItem? = synchronized(lock) {
        val safeName = File(imageFileName).name
        if (safeName != imageFileName || byteSize <= 0L) return@synchronized null

        ensureLoadedLocked()
        enforceLimitsLocked(autoExpireEnabled)

        val item = ClipboardItem(
            id = UUID.randomUUID().toString(),
            type = ClipType.IMAGE,
            imageFileName = safeName,
            mimeType = mimeType,
            byteSize = byteSize,
            createdAtMs = clock(),
            isPinned = false
        )
        items.add(0, item)
        enforceLimitsLocked(autoExpireEnabled)
        saveLocked()
        item
    }

    fun saveImageFromUri(
        contentResolver: ContentResolver,
        uri: Uri,
        rawMimeType: String?,
        autoExpireEnabled: Boolean
    ): ClipboardItem? {
        val dir = getMediaDir()
        val rawBytes = try {
            contentResolver.openInputStream(uri)?.use { stream ->
                val buffer = ByteArrayOutputStream()
                val chunk = ByteArray(16 * 1024)
                var total = 0
                while (true) {
                    val read = stream.read(chunk)
                    if (read <= 0) break
                    total += read
                    if (total > MAX_SOURCE_IMAGE_BYTES) {
                        return null
                    }
                    buffer.write(chunk, 0, read)
                }
                buffer.toByteArray()
            }
        } catch (_: Exception) {
            null
        } ?: return null

        if (rawBytes.isEmpty()) return null

        val normalizedMime = when {
            rawMimeType?.contains("png", ignoreCase = true) == true -> "image/png"
            else -> "image/jpeg"
        }
        val extension = if (normalizedMime == "image/png") "png" else "jpg"
        val fileName = "clip_${UUID.randomUUID()}.$extension"
        val destFile = File(dir, fileName)
        val tempFile = File(dir, "$fileName.tmp")

        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(rawBytes, 0, rawBytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) {
            return null
        }

        val decodeOptions = BitmapFactory.Options().apply {
            inSampleSize = computeSampleSize(bounds.outWidth, bounds.outHeight, MAX_IMAGE_DIMENSION)
        }
        var decoded: Bitmap? = null
        var scaled: Bitmap? = null
        val written = try {
            decoded = BitmapFactory.decodeByteArray(rawBytes, 0, rawBytes.size, decodeOptions)
                ?: return null
            val maxDim = max(decoded.width, decoded.height)
            val targetBitmap = if (maxDim > MAX_IMAGE_DIMENSION) {
                val ratio = MAX_IMAGE_DIMENSION.toFloat() / maxDim.toFloat()
                val dstW = (decoded.width * ratio).roundToInt().coerceAtLeast(1)
                val dstH = (decoded.height * ratio).roundToInt().coerceAtLeast(1)
                scaled = Bitmap.createScaledBitmap(decoded, dstW, dstH, true)
                scaled
            } else {
                decoded
            }

            FileOutputStream(tempFile).use { fos ->
                val format = if (normalizedMime == "image/png") {
                    Bitmap.CompressFormat.PNG
                } else {
                    Bitmap.CompressFormat.JPEG
                }
                val quality = if (format == Bitmap.CompressFormat.PNG) 100 else 86
                if (!targetBitmap.compress(format, quality, fos)) {
                    return null
                }
                fos.flush()
            }
            if (!tempFile.renameTo(destFile)) {
                tempFile.delete()
                return null
            }
            true
        } catch (_: Exception) {
            tempFile.delete()
            destFile.delete()
            false
        } finally {
            if (scaled != null && scaled !== decoded) {
                scaled.recycle()
            }
            decoded?.recycle()
        }

        if (!written || !destFile.exists()) return null
        return addImageClipRecord(
            imageFileName = fileName,
            mimeType = normalizedMime,
            byteSize = destFile.length(),
            autoExpireEnabled = autoExpireEnabled
        )
    }

    fun togglePin(id: String, autoExpireEnabled: Boolean): List<ClipboardItem> = synchronized(lock) {
        ensureLoadedLocked()
        val idx = items.indexOfFirst { it.id == id }
        if (idx >= 0) {
            val current = items[idx]
            items[idx] = current.copy(isPinned = !current.isPinned)
            enforceLimitsLocked(autoExpireEnabled)
            saveLocked()
        }
        sortedCopyLocked()
    }

    fun deleteItem(id: String): List<ClipboardItem> = synchronized(lock) {
        ensureLoadedLocked()
        val idx = items.indexOfFirst { it.id == id }
        if (idx >= 0) {
            val removed = items.removeAt(idx)
            deleteMediaFileFor(removed)
            saveLocked()
        }
        sortedCopyLocked()
    }

    /**
     * Called after an image clip was successfully committed to a text field.
     * Only unpinned image clips are removed; text/link clips and pinned items are kept.
     */
    fun deleteImageAfterPaste(id: String): List<ClipboardItem> = synchronized(lock) {
        ensureLoadedLocked()
        val idx = items.indexOfFirst { it.id == id }
        if (idx >= 0) {
            val target = items[idx]
            if (target.type == ClipType.IMAGE && !target.isPinned) {
                items.removeAt(idx)
                deleteMediaFileFor(target)
                saveLocked()
            }
        }
        sortedCopyLocked()
    }

    fun clearRecent(): List<ClipboardItem> = synchronized(lock) {
        ensureLoadedLocked()
        val iter = items.iterator()
        var changed = false
        while (iter.hasNext()) {
            val item = iter.next()
            if (!item.isPinned) {
                deleteMediaFileFor(item)
                iter.remove()
                changed = true
            }
        }
        if (changed) {
            saveLocked()
        }
        sortedCopyLocked()
    }

    fun clearAll(): List<ClipboardItem> = synchronized(lock) {
        ensureLoadedLocked()
        items.forEach(::deleteMediaFileFor)
        items.clear()
        deleteOrphanedMediaLocked()
        saveLocked()
        emptyList()
    }

    private fun ensureLoadedLocked() {
        if (loaded) return
        loaded = true
        items.clear()
        if (!historyFile.exists()) {
            deleteOrphanedMediaLocked()
            return
        }
        try {
            val raw = historyFile.readText(Charsets.UTF_8)
            val parsed: List<ClipboardItem>? = gson.fromJson(raw, listType)
            if (parsed != null) {
                for (item in parsed) {
                    if (item.type == ClipType.IMAGE) {
                        val file = resolveImageFile(item)
                        if (file != null && file.exists() && file.length() > 0L) {
                            items.add(item)
                        }
                    } else if (item.text.isNotBlank()) {
                        items.add(item)
                    }
                }
            }
        } catch (_: Exception) {
            items.clear()
        }
        deleteOrphanedMediaLocked()
    }

    private fun enforceLimitsLocked(autoExpireEnabled: Boolean): Boolean {
        var changed = false
        val now = clock()

        // 1. Optional 24-hour auto-clear for unpinned items (default OFF).
        if (autoExpireEnabled) {
            val cutoff = now - AUTO_EXPIRE_MS
            val iter = items.iterator()
            while (iter.hasNext()) {
                val item = iter.next()
                if (!item.isPinned && item.createdAtMs < cutoff) {
                    deleteMediaFileFor(item)
                    iter.remove()
                    changed = true
                }
            }
        }

        // 2. Cap pinned items at MAX_PINNED_ITEMS (keep newest first).
        val pinned = items.filter { it.isPinned }.sortedByDescending { it.createdAtMs }
        if (pinned.size > MAX_PINNED_ITEMS) {
            val toRemoveIds = pinned.drop(MAX_PINNED_ITEMS).map { it.id }.toSet()
            val iter = items.iterator()
            while (iter.hasNext()) {
                val item = iter.next()
                if (item.id in toRemoveIds) {
                    deleteMediaFileFor(item)
                    iter.remove()
                    changed = true
                }
            }
        }

        // 3. Cap unpinned items at MAX_UNPINNED_ITEMS (100, keep newest first).
        val unpinned = items.filter { !it.isPinned }.sortedByDescending { it.createdAtMs }
        if (unpinned.size > MAX_UNPINNED_ITEMS) {
            val toRemoveIds = unpinned.drop(MAX_UNPINNED_ITEMS).map { it.id }.toSet()
            val iter = items.iterator()
            while (iter.hasNext()) {
                val item = iter.next()
                if (item.id in toRemoveIds) {
                    deleteMediaFileFor(item)
                    iter.remove()
                    changed = true
                }
            }
        }

        // 4. Cap total unpinned image storage at 15 MB (evict oldest unpinned images first).
        var unpinnedImageBytes = items
            .filter { !it.isPinned && it.type == ClipType.IMAGE }
            .sumOf { it.byteSize }
        if (unpinnedImageBytes > MAX_UNPINNED_IMAGE_BYTES) {
            val oldestUnpinnedImages = items
                .filter { !it.isPinned && it.type == ClipType.IMAGE }
                .sortedBy { it.createdAtMs }
            for (img in oldestUnpinnedImages) {
                if (unpinnedImageBytes <= MAX_UNPINNED_IMAGE_BYTES) break
                deleteMediaFileFor(img)
                items.removeAll { it.id == img.id }
                unpinnedImageBytes -= img.byteSize
                changed = true
            }
        }

        if (changed) {
            deleteOrphanedMediaLocked()
        }
        return changed
    }

    private fun sortedCopyLocked(): List<ClipboardItem> {
        val pinned = items.filter { it.isPinned }.sortedByDescending { it.createdAtMs }
        val unpinned = items.filter { !it.isPinned }.sortedByDescending { it.createdAtMs }
        return pinned + unpinned
    }

    private fun saveLocked() {
        try {
            historyFile.parentFile?.mkdirs()
            val serialized = gson.toJson(sortedCopyLocked())
            tmpFile.writeText(serialized, Charsets.UTF_8)
            if (!tmpFile.renameTo(historyFile)) {
                historyFile.writeText(serialized, Charsets.UTF_8)
                tmpFile.delete()
            }
        } catch (_: Exception) {
            tmpFile.delete()
        }
    }

    private fun deleteMediaFileFor(item: ClipboardItem) {
        if (item.type != ClipType.IMAGE) return
        resolveImageFile(item)?.let { file ->
            if (file.exists()) {
                file.delete()
            }
        }
    }

    private fun deleteOrphanedMediaLocked() {
        val dir = mediaDir
        if (!dir.exists() || !dir.isDirectory) return
        val referenced = items.mapNotNull { it.imageFileName }.toSet()
        dir.listFiles()?.forEach { file ->
            if (file.isFile && file.name !in referenced) {
                file.delete()
            }
        }
    }

    companion object {
        const val HISTORY_FILENAME = "clipboard_history.json"
        const val MEDIA_DIR_NAME = "clipboard_media"
        const val MAX_UNPINNED_ITEMS = 100
        const val MAX_PINNED_ITEMS = 5
        const val MAX_TEXT_LENGTH = 10_000
        const val AUTO_EXPIRE_MS = 24L * 60L * 60L * 1000L
        const val MAX_UNPINNED_IMAGE_BYTES = 15L * 1024L * 1024L
        const val MAX_SOURCE_IMAGE_BYTES = 25 * 1024 * 1024
        const val MAX_IMAGE_DIMENSION = 1600
        private const val LEGACY_SENSITIVE_EXTRA = "android.content.extra.IS_SENSITIVE"
        private val URL_REGEX = Regex("https?://\\S+", RegexOption.IGNORE_CASE)

        fun detectClipType(text: String): ClipType {
            return if (URL_REGEX.containsMatchIn(text)) ClipType.LINK else ClipType.TEXT
        }

        fun isSensitiveClip(
            description: ClipDescription?,
            sdkInt: Int = Build.VERSION.SDK_INT
        ): Boolean {
            val extras = description?.extras ?: return false
            val api33Flag = if (sdkInt >= Build.VERSION_CODES.TIRAMISU) {
                extras.getBoolean(ClipDescription.EXTRA_IS_SENSITIVE, false)
            } else {
                false
            }
            val legacyFlag = extras.getBoolean(LEGACY_SENSITIVE_EXTRA, false)
            return isSensitiveFlagSet(api33Flag, legacyFlag, sdkInt)
        }

        fun isSensitiveFlagSet(
            api33SensitiveExtra: Boolean,
            legacySensitiveExtra: Boolean,
            sdkInt: Int
        ): Boolean {
            if (sdkInt >= Build.VERSION_CODES.TIRAMISU && api33SensitiveExtra) {
                return true
            }
            return legacySensitiveExtra
        }

        fun computeSampleSize(width: Int, height: Int, maxDim: Int): Int {
            var sampleSize = 1
            if (width > maxDim || height > maxDim) {
                val halfW = width / 2
                val halfH = height / 2
                while ((halfW / sampleSize) >= maxDim || (halfH / sampleSize) >= maxDim) {
                    sampleSize *= 2
                }
            }
            return sampleSize
        }
    }
}
