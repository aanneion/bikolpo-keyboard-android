package com.sajjadamin.bikolpo.core.emoji

import android.content.Context
import android.graphics.Paint
import android.os.Build

enum class EmojiCategory(
    val id: Int,
    val label: String,
    val iconEmoji: String
) {
    RECENT(0, "Recent", "🕒"),
    SMILEYS(1, "Smileys", "😀"),
    PEOPLE(2, "People", "👋"),
    NATURE(3, "Nature", "🌿"),
    FOOD(4, "Food", "☕"),
    TRAVEL(5, "Travel", "✈️"),
    ACTIVITIES(6, "Objects", "⚽"),
    SYMBOLS(7, "Symbols & Flags", "🏁");

    companion object {
        fun fromId(id: Int): EmojiCategory? = entries.find { it.id == id }
    }
}

data class EmojiEntry(
    val emoji: String,
    val categoryId: Int,
    val supportsSkinTone: Boolean = false
)

object EmojiCatalog {
    val SKIN_TONE_MODIFIERS: List<String> = listOf(
        "",
        "\uD83C\uDFFB", // Light 🏻
        "\uD83C\uDFFC", // Medium-Light 🏼
        "\uD83C\uDFFD", // Medium 🏽
        "\uD83C\uDFFE", // Medium-Dark 🏾
        "\uD83C\uDFFF"  // Dark 🏿
    )

    val STARTER_RECENT: List<String> = listOf(
        "😂", "❤️", "😍", "😭", "😊", "🙏", "👍", "🔥",
        "✨", "🥰", "💯", "🎉", "🤲", "🌙", "🇧🇩", "😅"
    )

    @Volatile
    private var cachedByCategory: Map<Int, List<EmojiEntry>>? = null

    fun loadCategories(
        context: Context,
        glyphChecker: ((String) -> Boolean)? = null
    ): Map<Int, List<EmojiEntry>> {
        cachedByCategory?.let { return it }
        val loaded = context.assets.open("emojis.tsv").bufferedReader(Charsets.UTF_8).use { reader ->
            val checker = glyphChecker ?: defaultGlyphChecker()
            parseCatalog(reader.lineSequence(), checker)
        }
        cachedByCategory = loaded
        return loaded
    }

    internal fun parseCatalog(
        lines: Sequence<String>,
        glyphChecker: (String) -> Boolean = { true }
    ): Map<Int, List<EmojiEntry>> {
        val grouped = HashMap<Int, MutableList<EmojiEntry>>(8)
        for (raw in lines) {
            if (raw.isBlank()) continue
            val parts = raw.split('\t')
            if (parts.size < 2) continue
            val catId = parts[0].toIntOrNull() ?: continue
            val emoji = parts[1].trim()
            if (emoji.isEmpty() || !glyphChecker(emoji)) continue
            val tone = parts.getOrNull(2)?.trim() == "1"
            grouped.getOrPut(catId) { mutableListOf() }
                .add(EmojiEntry(emoji = emoji, categoryId = catId, supportsSkinTone = tone))
        }
        return grouped
    }

    fun applySkinTone(baseEmoji: String, toneModifier: String): String {
        if (toneModifier.isEmpty()) return baseEmoji
        val zwjIdx = baseEmoji.indexOf('\u200D')
        return if (zwjIdx > 0) {
            val prefix = baseEmoji.substring(0, zwjIdx).trimEnd('\uFE0F')
            prefix + toneModifier + baseEmoji.substring(zwjIdx)
        } else {
            val cleanBase = baseEmoji.trimEnd('\uFE0F')
            cleanBase + toneModifier
        }
    }

    fun skinToneVariants(baseEmoji: String): List<String> =
        SKIN_TONE_MODIFIERS.map { mod -> applySkinTone(baseEmoji, mod) }

    private fun defaultGlyphChecker(): (String) -> Boolean {
        val paint = Paint()
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            { emoji -> runCatching { paint.hasGlyph(emoji) }.getOrDefault(true) }
        } else {
            { true }
        }
    }
}
