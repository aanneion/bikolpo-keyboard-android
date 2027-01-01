package com.sajjadamin.bikolpo.core.emoji

import android.content.SharedPreferences
import com.sajjadamin.bikolpo.core.prefs.BikolpoPreferences
import com.sajjadamin.bikolpo.core.prefs.VoiceIsolationMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class EmojiAndVoiceIsolationTest {

    private class InMemorySharedPreferences : SharedPreferences {
        private val data = mutableMapOf<String, Any?>()
        private val listeners = mutableSetOf<SharedPreferences.OnSharedPreferenceChangeListener>()

        override fun getAll(): MutableMap<String, *> = data.toMutableMap()
        override fun getString(key: String?, defValue: String?): String? =
            (data[key] as? String) ?: defValue
        override fun getStringSet(key: String?, defValues: MutableSet<String>?): MutableSet<String>? =
            defValues
        override fun getInt(key: String?, defValue: Int): Int =
            (data[key] as? Int) ?: defValue
        override fun getLong(key: String?, defValue: Long): Long =
            (data[key] as? Long) ?: defValue
        override fun getFloat(key: String?, defValue: Float): Float =
            (data[key] as? Float) ?: defValue
        override fun getBoolean(key: String?, defValue: Boolean): Boolean =
            (data[key] as? Boolean) ?: defValue
        override fun contains(key: String?): Boolean = data.containsKey(key)

        override fun edit(): SharedPreferences.Editor = object : SharedPreferences.Editor {
            private val pending = mutableMapOf<String, Any?>()
            private var clearAll = false

            override fun putString(key: String?, value: String?): SharedPreferences.Editor = apply {
                if (key != null) pending[key] = value
            }
            override fun putStringSet(key: String?, values: MutableSet<String>?): SharedPreferences.Editor = this
            override fun putInt(key: String?, value: Int): SharedPreferences.Editor = apply {
                if (key != null) pending[key] = value
            }
            override fun putLong(key: String?, value: Long): SharedPreferences.Editor = apply {
                if (key != null) pending[key] = value
            }
            override fun putFloat(key: String?, value: Float): SharedPreferences.Editor = apply {
                if (key != null) pending[key] = value
            }
            override fun putBoolean(key: String?, value: Boolean): SharedPreferences.Editor = apply {
                if (key != null) pending[key] = value
            }
            override fun remove(key: String?): SharedPreferences.Editor = apply {
                if (key != null) pending[key] = null
            }
            override fun clear(): SharedPreferences.Editor = apply { clearAll = true }
            override fun commit(): Boolean {
                apply()
                return true
            }
            override fun apply() {
                if (clearAll) data.clear()
                val changedKeys = pending.keys.toList()
                for ((k, v) in pending) {
                    if (v == null) data.remove(k) else data[k] = v
                }
                changedKeys.forEach { k ->
                    listeners.forEach { it.onSharedPreferenceChanged(this@InMemorySharedPreferences, k) }
                }
            }
        }

        override fun registerOnSharedPreferenceChangeListener(
            listener: SharedPreferences.OnSharedPreferenceChangeListener?
        ) {
            if (listener != null) listeners.add(listener)
        }

        override fun unregisterOnSharedPreferenceChangeListener(
            listener: SharedPreferences.OnSharedPreferenceChangeListener?
        ) {
            if (listener != null) listeners.remove(listener)
        }
    }

    @Test
    fun voiceIsolationModeDefaultsToBalancedAndPersistsAllModes() {
        val backing = InMemorySharedPreferences()
        val prefs = BikolpoPreferences(backing)

        assertEquals(VoiceIsolationMode.BALANCED, prefs.getVoiceIsolationMode())
        assertEquals(VoiceIsolationMode.BALANCED, prefs.voiceIsolationMode.value)

        prefs.setVoiceIsolationMode(VoiceIsolationMode.OFF)
        assertEquals(VoiceIsolationMode.OFF, prefs.getVoiceIsolationMode())

        prefs.setVoiceIsolationMode(VoiceIsolationMode.STRONG)
        assertEquals(VoiceIsolationMode.STRONG, prefs.getVoiceIsolationMode())

        // Reloading from backing storage preserves mode cleanly.
        val reloaded = BikolpoPreferences(backing)
        assertEquals(VoiceIsolationMode.STRONG, reloaded.getVoiceIsolationMode())
    }

    @Test
    fun emojiPreferencesDefaultOnAndRecentEmojisEnforceMruCap() {
        val prefs = BikolpoPreferences(InMemorySharedPreferences())

        assertTrue(prefs.isEmojiKeyEnabled())
        assertTrue(prefs.isEmojiSuggestionsEnabled())

        prefs.setEmojiKeyEnabled(false)
        prefs.setEmojiSuggestionsEnabled(false)
        assertFalse(prefs.isEmojiKeyEnabled())
        assertFalse(prefs.isEmojiSuggestionsEnabled())

        // Record 35 distinct emojis; only most recent 30 should be retained.
        val baseCodePoint = 0x1F600
        for (i in 0 until 35) {
            val emoji = String(Character.toChars(baseCodePoint + i))
            prefs.recordRecentEmoji(emoji)
        }

        val recents = prefs.getRecentEmojis()
        assertEquals(BikolpoPreferences.MAX_RECENT_EMOJIS, recents.size)
        assertEquals(String(Character.toChars(baseCodePoint + 34)), recents.first())
        assertEquals(String(Character.toChars(baseCodePoint + 5)), recents.last())

        // Re-recording an existing emoji moves it back to index 0 without duplicating.
        val moved = String(Character.toChars(baseCodePoint + 10))
        prefs.recordRecentEmoji(moved)
        val afterMove = prefs.getRecentEmojis()
        assertEquals(BikolpoPreferences.MAX_RECENT_EMOJIS, afterMove.size)
        assertEquals(moved, afterMove.first())
        assertEquals(1, afterMove.count { it == moved })
    }

    @Test
    fun emojiCatalogParsesTsvAndGeneratesSkinToneVariants() {
        val lines = sequenceOf(
            "1\t😀\t0",
            "2\t👍\t1",
            "7\t🇧🇩\t0",
            ""
        )
        val parsed = EmojiCatalog.parseCatalog(lines) { true }
        assertEquals(1, parsed[1]?.size)
        assertEquals("😀", parsed[1]?.first()?.emoji)
        assertFalse(parsed[1]?.first()?.supportsSkinTone ?: true)

        assertEquals(1, parsed[2]?.size)
        assertTrue(parsed[2]?.first()?.supportsSkinTone ?: false)

        val variants = EmojiCatalog.skinToneVariants("👍")
        assertEquals(6, variants.size)
        assertEquals("👍", variants[0])
        assertTrue(variants.contains("👍🏽"))

        // ZWJ sequences insert skin tone modifier before ZWJ cleanly.
        val zwjToned = EmojiCatalog.applySkinTone("🙋‍♂️", "\uD83C\uDFFD")
        assertEquals("🙋\uD83C\uDFFD\u200D♂️", zwjToned)
    }

    @Test
    fun emojiSuggestionIndexMatchesBanglaAndEnglishKeywords() {
        assertEquals(listOf("🇧🇩"), EmojiSuggestionIndex.suggest("bangladesh"))
        assertEquals(listOf("🇧🇩"), EmojiSuggestionIndex.suggest("বাংলাদেশ"))
        assertEquals(listOf("🤲"), EmojiSuggestionIndex.suggest("dua"))
        assertEquals(listOf("🤲"), EmojiSuggestionIndex.suggest("দোয়া"))
        assertEquals(listOf("❤️", "🥰"), EmojiSuggestionIndex.suggest("love"))
        assertTrue(EmojiSuggestionIndex.suggest("").isEmpty())
    }
}
