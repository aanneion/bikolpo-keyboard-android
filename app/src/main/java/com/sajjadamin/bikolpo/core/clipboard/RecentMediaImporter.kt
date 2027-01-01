package com.sajjadamin.bikolpo.core.clipboard

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.provider.MediaStore
import androidx.core.content.ContextCompat

/**
 * Imports recently downloaded images and screenshots from MediaStore into the clipboard
 * history as image clips. Only images in Download / Screenshots folders are considered.
 *
 * Requires READ_MEDIA_IMAGES (API 33+) or READ_EXTERNAL_STORAGE (API 24-32). Without the
 * permission [importNew] does nothing.
 */
object RecentMediaImporter {

    const val MAX_IMPORT_PER_RUN = 20

    fun requiredPermission(): String =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            Manifest.permission.READ_MEDIA_IMAGES
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }

    fun hasPermission(context: Context): Boolean =
        ContextCompat.checkSelfPermission(context, requiredPermission()) ==
            PackageManager.PERMISSION_GRANTED

    private data class Candidate(val id: Long, val dateAddedSec: Long, val mime: String?)

    /**
     * Imports images added after [lastSeenSec] (unix seconds). Returns the new high-water mark
     * that the caller should persist. If nothing new was found, [lastSeenSec] is returned.
     */
    fun importNew(
        context: Context,
        store: ClipboardHistoryStore,
        lastSeenSec: Long,
        autoExpireEnabled: Boolean
    ): Long {
        if (!hasPermission(context)) return lastSeenSec

        val candidates = queryCandidates(context, lastSeenSec)
        if (candidates.isEmpty()) return lastSeenSec

        val newest = candidates.takeLast(MAX_IMPORT_PER_RUN)
        for (candidate in newest) {
            val uri = ContentUris.withAppendedId(
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                candidate.id
            )
            try {
                store.saveImageFromUri(
                    contentResolver = context.contentResolver,
                    uri = uri,
                    rawMimeType = candidate.mime ?: "image/jpeg",
                    autoExpireEnabled = autoExpireEnabled
                )
            } catch (_: Exception) {
                // Skip unreadable files; keep importing the rest.
            }
        }
        return candidates.maxOf { it.dateAddedSec }
    }

    private fun queryCandidates(context: Context, lastSeenSec: Long): List<Candidate> {
        val isQ = Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q
        val isR = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R

        val projection = buildList {
            add(MediaStore.Images.Media._ID)
            add(MediaStore.Images.Media.DATE_ADDED)
            add(MediaStore.Images.Media.MIME_TYPE)
            if (isQ) add(MediaStore.Images.Media.RELATIVE_PATH) else add(MediaStore.Images.Media.DATA)
        }.toTypedArray()

        val selection = buildString {
            append("${MediaStore.Images.Media.DATE_ADDED} > ?")
            if (isR) append(" AND ${MediaStore.Images.Media.IS_PENDING} = 0")
        }

        val result = mutableListOf<Candidate>()
        try {
            context.contentResolver.query(
                MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                projection,
                selection,
                arrayOf(lastSeenSec.toString()),
                "${MediaStore.Images.Media.DATE_ADDED} ASC"
            )?.use { cursor ->
                val idCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media._ID)
                val dateCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.DATE_ADDED)
                val mimeCol = cursor.getColumnIndexOrThrow(MediaStore.Images.Media.MIME_TYPE)
                val pathCol = if (isQ) {
                    cursor.getColumnIndexOrThrow(MediaStore.Images.Media.RELATIVE_PATH)
                } else {
                    cursor.getColumnIndexOrThrow(MediaStore.Images.Media.DATA)
                }
                while (cursor.moveToNext()) {
                    val path = cursor.getString(pathCol)?.lowercase().orEmpty()
                    if (!isWantedFolder(path)) continue
                    result += Candidate(
                        id = cursor.getLong(idCol),
                        dateAddedSec = cursor.getLong(dateCol),
                        mime = cursor.getString(mimeCol)
                    )
                }
            }
        } catch (_: Exception) {
            return emptyList()
        }
        return result
    }

    /** Matches Download and Screenshots folders (e.g. "Download/", "Pictures/Screenshots/"). */
    internal fun isWantedFolder(path: String): Boolean =
        path.contains("download") || path.contains("screenshot")
}
