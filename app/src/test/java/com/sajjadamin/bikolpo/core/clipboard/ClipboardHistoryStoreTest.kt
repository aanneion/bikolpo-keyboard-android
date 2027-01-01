package com.sajjadamin.bikolpo.core.clipboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

class ClipboardHistoryStoreTest {

    @Test
    fun textDeduplicationUrlDetectionAndThirtyItemCapWorkCleanly() {
        val dir = Files.createTempDirectory("bikolpo_clip_test").toFile()
        try {
            var now = 1_000_000L
            val store = ClipboardHistoryStore(dir) { now }

            val link = store.addTextClip("Check https://bikolpo.app/docs", autoExpireEnabled = false)
            assertNotNull(link)
            assertEquals(ClipType.LINK, link?.type)

            // Add 104 more unique items (total 105) -> unpinned capped at 100.
            for (i in 1..104) {
                now += 10L
                val added = store.addTextClip("item-$i", autoExpireEnabled = false)
                assertEquals(ClipType.TEXT, added?.type)
            }
            val list = store.getItems(autoExpireEnabled = false)
            assertEquals(100, list.size)
            assertEquals("item-104", list.first().text)
            assertFalse(list.any { it.text == "Check https://bikolpo.app/docs" })

            // Pinning an item preserves it across further additions & moves to top on re-copy.
            val targetId = list[5].id
            val targetText = list[5].text
            store.togglePin(targetId, autoExpireEnabled = false)
            now += 10L
            val reAdded = store.addTextClip(targetText, autoExpireEnabled = false)
            assertTrue(reAdded!!.isPinned)

            val reloaded = ClipboardHistoryStore(dir) { now }.getItems(autoExpireEnabled = false)
            assertTrue(reloaded.first().isPinned)
            assertEquals(targetText, reloaded.first().text)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun optionalAutoExpireRespectsDefaultOffAndRemovesOldUnpinnedOnlyWhenOn() {
        val dir = Files.createTempDirectory("bikolpo_clip_exp").toFile()
        try {
            var now = 1_000_000L
            val store = ClipboardHistoryStore(dir) { now }

            val pinned = store.addTextClip("keep-me", autoExpireEnabled = false)!!
            store.togglePin(pinned.id, autoExpireEnabled = false)
            store.addTextClip("expire-me", autoExpireEnabled = false)

            // Advance 25 hours
            now += ClipboardHistoryStore.AUTO_EXPIRE_MS + 3_600_000L

            // With autoExpire OFF (default), both stay
            val stillBoth = store.getItems(autoExpireEnabled = false)
            assertEquals(2, stillBoth.size)

            // With autoExpire ON, unpinned older than 24h is removed while pinned remains
            val afterSweep = store.getItems(autoExpireEnabled = true)
            assertEquals(1, afterSweep.size)
            assertEquals("keep-me", afterSweep[0].text)
            assertTrue(afterSweep[0].isPinned)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun imageFifteenMbBudgetEvictsOldestUnpinnedAndCleansFiles() {
        val dir = Files.createTempDirectory("bikolpo_clip_img").toFile()
        try {
            var now = 10_000L
            val store = ClipboardHistoryStore(dir) { now }
            val mediaDir = store.getMediaDir()

            fun createDummyImage(name: String, bytes: Int): ClipboardItem {
                now += 100L
                val f = File(mediaDir, name)
                f.writeBytes(ByteArray(bytes))
                return store.addImageClipRecord(name, "image/jpeg", bytes.toLong(), autoExpireEnabled = false)!!
            }

            val img1 = createDummyImage("img1.jpg", 6 * 1024 * 1024)
            val img2 = createDummyImage("img2.jpg", 6 * 1024 * 1024)
            val img3 = createDummyImage("img3.jpg", 6 * 1024 * 1024) // total 18 MB > 15 MB

            val items = store.getItems(autoExpireEnabled = false)
            assertEquals(2, items.size)
            assertFalse(File(mediaDir, img1.imageFileName!!).exists())
            assertTrue(File(mediaDir, img2.imageFileName!!).exists())
            assertTrue(File(mediaDir, img3.imageFileName!!).exists())

            // Delete & clearRecent also delete backing media files
            store.togglePin(img2.id, autoExpireEnabled = false)
            store.clearRecent()
            assertTrue(File(mediaDir, img2.imageFileName!!).exists())
            assertFalse(File(mediaDir, img3.imageFileName!!).exists())

            store.clearAll()
            assertFalse(File(mediaDir, img2.imageFileName!!).exists())
            assertEquals(0, store.getItems(autoExpireEnabled = false).size)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun sensitiveClipFlagsAndBlankInputsAreSkipped() {
        val dir = Files.createTempDirectory("bikolpo_clip_sens").toFile()
        try {
            val store = ClipboardHistoryStore(dir)
            assertNull(store.addTextClip("   ", autoExpireEnabled = false))

            assertTrue(ClipboardHistoryStore.isSensitiveFlagSet(api33SensitiveExtra = true, legacySensitiveExtra = false, sdkInt = 33))
            assertTrue(ClipboardHistoryStore.isSensitiveFlagSet(api33SensitiveExtra = false, legacySensitiveExtra = true, sdkInt = 29))
            assertFalse(ClipboardHistoryStore.isSensitiveFlagSet(api33SensitiveExtra = false, legacySensitiveExtra = false, sdkInt = 34))
        } finally {
            dir.deleteRecursively()
        }
    }
}
