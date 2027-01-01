package com.sajjadamin.bikolpo.core.clipboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.file.Files

class ClipboardImagePasteTest {

    @Test
    fun imageAfterPasteIsDeletedButTextAndPinnedImagesStay() {
        val dir = Files.createTempDirectory("bikolpo_paste_test").toFile()
        try {
            var now = 1_000_000L
            val store = ClipboardHistoryStore(dir) { now }

            val text = store.addTextClip("keep me", autoExpireEnabled = false)
            assertNotNull(text)
            now += 10L
            val img = store.addImageClipRecord("a.jpg", "image/jpeg", 1024L, autoExpireEnabled = false)
            assertNotNull(img)
            now += 10L
            val pinnedImg = store.addImageClipRecord("b.jpg", "image/jpeg", 1024L, autoExpireEnabled = false)
            assertNotNull(pinnedImg)
            store.togglePin(pinnedImg!!.id, autoExpireEnabled = false)

            // Paste of the unpinned image -> removed.
            val afterUnpinnedPaste = store.deleteImageAfterPaste(img!!.id)
            assertFalse(afterUnpinnedPaste.any { it.id == img.id })

            // Paste of a pinned image -> kept.
            val afterPinnedPaste = store.deleteImageAfterPaste(pinnedImg.id)
            assertTrue(afterPinnedPaste.any { it.id == pinnedImg.id })

            // Text clip is never touched by the image-paste path.
            val afterTextCall = store.deleteImageAfterPaste(text!!.id)
            assertTrue(afterTextCall.any { it.id == text.id })
            assertEquals(2, afterTextCall.size)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun pinnedCapIsFive() {
        val dir = Files.createTempDirectory("bikolpo_pin_cap_test").toFile()
        try {
            var now = 1_000_000L
            val store = ClipboardHistoryStore(dir) { now }
            val ids = (1..6).map {
                now += 10L
                store.addTextClip("pin-$it", autoExpireEnabled = false)!!.id
            }
            ids.forEach { store.togglePin(it, autoExpireEnabled = false) }
            val list = store.getItems(autoExpireEnabled = false)
            assertEquals(5, list.count { it.isPinned })
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun onlyDownloadAndScreenshotFoldersAreImported() {
        assertTrue(RecentMediaImporter.isWantedFolder("download/"))
        assertTrue(RecentMediaImporter.isWantedFolder("pictures/screenshots/"))
        assertTrue(RecentMediaImporter.isWantedFolder("/storage/emulated/0/download"))
        assertFalse(RecentMediaImporter.isWantedFolder("dcim/camera/"))
        assertFalse(RecentMediaImporter.isWantedFolder("pictures/whatsapp images/"))
    }
}
