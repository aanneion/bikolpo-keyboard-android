package com.sajjadamin.bikolpo.core.typing

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class ProfileBackupCodecTest {

    @Test
    fun compressedZipRoundTripPreservesUtf8Payload() {
        val original = """
            {"schema_version":2,"typing_preferences":{"hindi_selections":{"hindi":"हिंदी","zindagi":"ज़िंदगी"}},"urdu_typing_preferences":{"shukriya":"شکریہ","inshallah":"ان شاء اللہ"},"next_word_by_language":{"bn":{"bigrams":{"আমি":[["এখন",3]]}},"ar":{"bigrams":{"شكرا":[["جزيلا",2]]}},"ur":{"bigrams":{"آپ":[["کیسے",2]]}}}}
        """.trimIndent()

        val zipBytes = ByteArrayOutputStream().use { out ->
            ProfileBackupCodec.writeCompressedZip(out, original)
            out.toByteArray()
        }

        // Magic header PK\x03\x04 + noticeably smaller or clean restore
        assertEquals(0x50, zipBytes[0].toInt() and 0xFF)
        assertEquals(0x4B, zipBytes[1].toInt() and 0xFF)

        val restored = ProfileBackupCodec.readBackupPayload(ByteArrayInputStream(zipBytes))
        assertEquals(original, restored)
    }

    @Test
    fun legacyPlainTextBackupIsAcceptedCleanly() {
        val legacy = """{"schema_version":1,"next_word_preferences":{"bigrams":{"আমি":[["ভালো",1]]}}}"""
        val restored = ProfileBackupCodec.readBackupPayload(
            ByteArrayInputStream(legacy.toByteArray(Charsets.UTF_8))
        )
        assertEquals(legacy, restored)
    }

    @Test
    fun zipWithoutDataEntryIsRejected() {
        val emptyZip = ByteArrayOutputStream().use { out ->
            ZipOutputStream(out).use { zos ->
                zos.putNextEntry(ZipEntry("notes.txt"))
                zos.write("hello".toByteArray(Charsets.UTF_8))
                zos.closeEntry()
            }
            out.toByteArray()
        }

        var failed = false
        try {
            ProfileBackupCodec.readBackupPayload(ByteArrayInputStream(emptyZip))
        } catch (_: IllegalArgumentException) {
            failed = true
        }
        assertTrue(failed)
    }

    @Test
    fun oversizedUncompressedPayloadTriggersZipBombGuard() {
        val bigPayload = ByteArray(21 * 1024 * 1024) { 'a'.code.toByte() }
        val bigZip = ByteArrayOutputStream().use { out ->
            ZipOutputStream(out).use { zos ->
                zos.putNextEntry(ZipEntry(ProfileBackupCodec.PROFILE_ENTRY_NAME))
                zos.write(bigPayload)
                zos.closeEntry()
            }
            out.toByteArray()
        }

        var failed = false
        try {
            ProfileBackupCodec.readBackupPayload(ByteArrayInputStream(bigZip))
        } catch (_: IllegalArgumentException) {
            failed = true
        }
        assertTrue(failed)
    }
}
