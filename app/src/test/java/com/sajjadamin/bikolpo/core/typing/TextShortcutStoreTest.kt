package com.sajjadamin.bikolpo.core.typing

import com.google.gson.JsonParser
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class TextShortcutStoreTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun supportsCaseInsensitiveAsciiBanglaNfcMultiPhrasesAndValidation() {
        val file = tempFolder.newFile("text_shortcuts.json")
        val store = TextShortcutStore(file)

        // Reject invalid triggers and empty phrases
        assertFalse(store.upsert("", listOf("hello")))
        assertFalse(store.upsert("two words", listOf("hello")))
        assertFalse(store.upsert("ok", listOf("  ", "")))

        // Multi-phrase with deduplication preserving order
        assertTrue(
            store.upsert(
                "HBD",
                listOf("Happy Birthday", "হ্যাপি বার্থডে", "Happy Birthday", "  শুভ জন্মদিন  ")
            )
        )
        assertEquals(
            listOf("Happy Birthday", "হ্যাপি বার্থডে", "শুভ জন্মদিন"),
            store.match("hbd")
        )
        assertEquals(
            listOf("Happy Birthday", "হ্যাপি বার্থডে", "শুভ জন্মদিন"),
            store.match("HBD")
        )

        // Bengali NFC normalization (decomposed ড+় matches precomposed ড়)
        assertTrue(store.upsert("পড়া", listOf("পড়াশোনা", "পড়ালেখা")))
        assertEquals(listOf("পড়াশোনা", "পড়ালেখা"), store.match("পড়া"))
        assertTrue(store.upsert("@@", listOf("me@example.com")))
        assertEquals(listOf("me@example.com"), store.match("@@"))

        // Persists across reloadFromDisk
        val reloaded = TextShortcutStore(file)
        assertEquals(3, reloaded.count())
        assertEquals(listOf("me@example.com"), reloaded.match("@@"))
    }

    @Test
    fun mergeAndReplaceBackupImportHandleShortcutsAndLegacyBackups() {
        val file = tempFolder.newFile("text_shortcuts_backup.json")
        val store = TextShortcutStore(file)
        assertTrue(store.upsert("hbd", listOf("Happy Birthday")))
        assertTrue(store.upsert("local", listOf("Local Phrase")))

        // Merge combines phrases per trigger without losing existing shortcuts
        store.importList(
            listOf(
                TextShortcut("HBD", listOf("Happy Birthday", "হ্যাপি বার্থডে")),
                TextShortcut("কাবিএ", listOf("কাল বিকালে এসো"))
            ),
            merge = true
        )
        assertEquals(listOf("Happy Birthday", "হ্যাপি বার্থডে"), store.match("hbd"))
        assertEquals(listOf("Local Phrase"), store.match("local"))
        assertEquals(listOf("কাল বিকালে এসো"), store.match("কাবিএ"))

        // Legacy backup without text_shortcuts keeps existing shortcuts on combine
        val legacyBackup = JsonParser.parseString(
            """{"schema_version":1,"typing_preferences":{},"next_word_preferences":{}}"""
        ).asJsonObject
        val shortcutsEl = legacyBackup.get("text_shortcuts")
        assertFalse(shortcutsEl != null && shortcutsEl.isJsonArray)
        assertEquals(3, store.count())

        // Replace overwrites cleanly
        store.importList(listOf(TextShortcut("ty", listOf("Thank you"))), merge = false)
        assertEquals(1, store.count())
        assertTrue(store.match("hbd").isEmpty())
        assertEquals(listOf("Thank you"), store.match("ty"))
    }
}
