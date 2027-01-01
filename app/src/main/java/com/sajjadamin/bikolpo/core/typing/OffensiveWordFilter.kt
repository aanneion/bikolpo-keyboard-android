package com.sajjadamin.bikolpo.core.typing

/**
 * Lightweight, allocation-free offensive word filter supporting English,
 * Bengali script, and common Romanized Bengali words.
 */
object OffensiveWordFilter {

    private val OUTER_PUNCT = charArrayOf(
        '.', ',', '?', '!', '।', '॥', ';', ':', '"', '\'', '(', ')', '[', ']', '{', '}',
        '“', '”', '‘', '’', '«', '»', '—', '–', '-', '/', '\\'
    )

    private val BLOCKED_WORDS: HashSet<String> = hashSetOf(
        // English
        "asshole", "bastard", "bitch", "bitches", "bullshit", "cock", "cunt",
        "dick", "dumbass", "fag", "faggot", "fuck", "fucked", "fucker",
        "fucking", "fucks", "motherfucker", "nigga", "nigger", "pussy",
        "shit", "shitty", "slut", "whore",
        // Romanized Bengali
        "bal", "bc", "bhodai", "bokachoda", "chod", "choda", "chud",
        "chuda", "chudi", "harami", "khanki", "khankir", "kuttar",
        "madarchod", "magi", "magir", "mc", "rendi", "shala", "shalar",
        "vodai",
        // Bengali script (precomposed)
        "কুত্তার", "খানকি", "খানকির", "চুদ", "চুদা", "চুদি", "চোদ", "চোদা",
        "বাল", "বোকাচোদা", "ভোদাই", "মাগি", "মাগির", "মাদারচোদ", "রেন্ডি",
        "শালা", "শালার", "হারামি"
    )

    fun normalizeToken(raw: String): String {
        val stripped = raw.trim().trim(*OUTER_PUNCT)
        if (stripped.isEmpty()) return ""
        return if (stripped.all { it.code < 128 }) {
            stripped.lowercase()
        } else {
            normalizeBanglaDecomposed(stripped)
        }
    }

    fun isOffensive(word: String): Boolean {
        val norm = normalizeToken(word)
        return norm.isNotEmpty() && BLOCKED_WORDS.contains(norm)
    }

    fun filterSuggestions(words: List<String>, enabled: Boolean): List<String> {
        if (!enabled || words.isEmpty()) return words
        return words.filterNot { isOffensive(it) }
    }

    fun filterNonOffensiveWords(words: List<String>, enabled: Boolean): List<String> {
        if (!enabled || words.isEmpty()) return words
        return words.filterNot { isOffensive(it) }
    }

    fun maskPhrase(text: String, enabled: Boolean): String {
        if (!enabled || text.isBlank()) return text
        val tokens = Regex("\\S+").findAll(text).toList()
        if (tokens.isEmpty()) return text

        val out = StringBuilder(text.length)
        var cursor = 0
        for (match in tokens) {
            if (match.range.first > cursor) {
                out.append(text, cursor, match.range.first)
            }
            val token = match.value
            if (isOffensive(token)) {
                out.append(maskTokenPreservingOuterPunct(token))
            } else {
                out.append(token)
            }
            cursor = match.range.last + 1
        }
        if (cursor < text.length) {
            out.append(text, cursor, text.length)
        }
        return out.toString()
    }

    private fun maskTokenPreservingOuterPunct(token: String): String {
        var start = 0
        var end = token.length
        while (start < end && token[start] in OUTER_PUNCT) start++
        while (end > start && token[end - 1] in OUTER_PUNCT) end--
        val core = token.substring(start, end)
        val maskedCore = when {
            core.length <= 1 -> "*"
            core.length == 2 -> "${core.first()}*"
            else -> buildString(core.length) {
                append(core.first())
                repeat(core.length - 2) { append('*') }
                append(core.last())
            }
        }
        return token.substring(0, start) + maskedCore + token.substring(end)
    }

    private fun normalizeBanglaDecomposed(input: String): String {
        val out = StringBuilder(input.length)
        var i = 0
        while (i < input.length) {
            val ch = input[i]
            if (i + 1 < input.length) {
                val next = input[i + 1]
                val combined = when {
                    ch == '\u09A1' && next == '\u09BC' -> '\u09DC'
                    ch == '\u09A2' && next == '\u09BC' -> '\u09DD'
                    ch == '\u09AF' && next == '\u09BC' -> '\u09DF'
                    ch == '\u09C7' && next == '\u09BE' -> '\u09CB'
                    ch == '\u09C7' && next == '\u09D7' -> '\u09CC'
                    else -> null
                }
                if (combined != null) {
                    out.append(combined)
                    i += 2
                    continue
                }
            }
            out.append(ch)
            i++
        }
        return out.toString()
    }
}
