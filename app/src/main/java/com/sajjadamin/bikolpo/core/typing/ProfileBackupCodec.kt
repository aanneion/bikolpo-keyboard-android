package com.sajjadamin.bikolpo.core.typing

import java.io.BufferedOutputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.io.PushbackInputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

object ProfileBackupCodec {
    const val PROFILE_ENTRY_NAME = "bikolpo-profile.json"
    const val MAX_BACKUP_UNCOMPRESSED_BYTES = 20 * 1024 * 1024

    fun writeCompressedZip(output: OutputStream, jsonPayload: String) {
        ZipOutputStream(BufferedOutputStream(output)).use { zipOut ->
            val entry = ZipEntry(PROFILE_ENTRY_NAME)
            zipOut.putNextEntry(entry)
            zipOut.write(jsonPayload.toByteArray(Charsets.UTF_8))
            zipOut.closeEntry()
            zipOut.flush()
        }
    }

    fun readBackupPayload(input: InputStream): String {
        val pushback = PushbackInputStream(input, 4)
        val header = ByteArray(4)
        var headerRead = 0
        while (headerRead < 4) {
            val n = pushback.read(header, headerRead, 4 - headerRead)
            if (n <= 0) break
            headerRead += n
        }
        if (headerRead > 0) {
            pushback.unread(header, 0, headerRead)
        }

        val isZipMagic = headerRead == 4 &&
            header[0] == 0x50.toByte() &&
            header[1] == 0x4B.toByte() &&
            header[2] == 0x03.toByte() &&
            header[3] == 0x04.toByte()

        if (!isZipMagic) {
            return readBoundedBytes(pushback, MAX_BACKUP_UNCOMPRESSED_BYTES).toString(Charsets.UTF_8)
        }

        ZipInputStream(pushback).use { zipIn ->
            var fallbackPayload: String? = null
            while (true) {
                val entry = zipIn.nextEntry ?: break
                if (entry.isDirectory) continue
                val cleanName = entry.name.substringAfterLast('/')
                if (entry.name.contains("..") || cleanName.isBlank()) continue

                if (cleanName == PROFILE_ENTRY_NAME) {
                    val bytes = readBoundedBytes(zipIn, MAX_BACKUP_UNCOMPRESSED_BYTES)
                    return bytes.toString(Charsets.UTF_8)
                }
                if (fallbackPayload == null && cleanName.endsWith(".json", ignoreCase = true)) {
                    val bytes = readBoundedBytes(zipIn, MAX_BACKUP_UNCOMPRESSED_BYTES)
                    fallbackPayload = bytes.toString(Charsets.UTF_8)
                }
            }
            return fallbackPayload ?: throw IllegalArgumentException("Backup contains no profile data")
        }
    }

    private fun readBoundedBytes(stream: InputStream, maxBytes: Int): ByteArray {
        val out = ByteArrayOutputStream()
        val chunk = ByteArray(16 * 1024)
        var total = 0
        while (true) {
            val read = stream.read(chunk)
            if (read <= 0) break
            total += read
            if (total > maxBytes) {
                throw IllegalArgumentException("Backup exceeds maximum allowed size")
            }
            out.write(chunk, 0, read)
        }
        return out.toByteArray()
    }
}
