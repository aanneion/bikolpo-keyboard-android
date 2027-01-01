package com.sajjadamin.bikolpo.core.typing

import com.google.gson.GsonBuilder
import com.google.gson.JsonArray
import com.google.gson.JsonObject
import com.google.gson.JsonParser
import java.io.File

data class TextShortcut(
    val trigger: String,
    val phrases: List<String>
)

/**
 * Lightweight, thread-safe on-device multi-expansion text shortcut store.
 * Persists atomically to `filesDir/text_shortcuts.json` without touching Rust core.
 */
class TextShortcutStore(
    private val storageFile: File?
) {
    constructor(dataDirPath: String) : this(
        if (dataDirPath.isBlank()) null else File(dataDirPath, SHORTCUTS_FILENAME)
    )

    private val lock = Any()
    private val shortcuts = LinkedHashMap<String, TextShortcut>()

    init {
        reloadFromDisk()
    }

    fun match(input: String): List<String> {
        val norm = normalizeTrigger(input) ?: return emptyList()
        synchronized(lock) {
            return shortcuts[norm]?.phrases ?: emptyList()
        }
    }

    fun getAll(): List<TextShortcut> {
        synchronized(lock) {
            return shortcuts.values.toList()
        }
    }

    fun count(): Int {
        synchronized(lock) {
            return shortcuts.size
        }
    }

    fun upsert(trigger: String, phrases: List<String>): Boolean {
        val normTrigger = normalizeTrigger(trigger) ?: return false
        val cleanedPhrases = cleanPhrases(phrases)
        if (cleanedPhrases.isEmpty()) return false

        synchronized(lock) {
            shortcuts[normTrigger] = TextShortcut(
                trigger = normTrigger,
                phrases = cleanedPhrases
            )
            saveAtomicLocked()
        }
        return true
    }

    fun delete(trigger: String): Boolean {
        val normTrigger = normalizeTrigger(trigger) ?: return false
        synchronized(lock) {
            val removed = shortcuts.remove(normTrigger) != null
            if (removed) {
                saveAtomicLocked()
            }
            return removed
        }
    }

    fun exportList(): List<TextShortcut> = getAll()

    fun importList(incoming: List<TextShortcut>, merge: Boolean) {
        synchronized(lock) {
            if (!merge) {
                shortcuts.clear()
            }
            for (item in incoming) {
                val normTrigger = normalizeTrigger(item.trigger) ?: continue
                val cleanedIncoming = cleanPhrases(item.phrases)
                if (cleanedIncoming.isEmpty()) continue

                if (merge) {
                    val existing = shortcuts[normTrigger]
                    if (existing != null) {
                        val combined = cleanPhrases(existing.phrases + cleanedIncoming)
                        shortcuts[normTrigger] = TextShortcut(normTrigger, combined)
                    } else {
                        shortcuts[normTrigger] = TextShortcut(normTrigger, cleanedIncoming)
                    }
                } else {
                    shortcuts[normTrigger] = TextShortcut(normTrigger, cleanedIncoming)
                }
            }
            saveAtomicLocked()
        }
    }

    fun reloadFromDisk() {
        val file = storageFile ?: return
        val loaded = LinkedHashMap<String, TextShortcut>()
        if (file.isFile) {
            try {
                val raw = file.readText(Charsets.UTF_8)
                val root = JsonParser.parseString(raw)
                if (root.isJsonArray) {
                    for (item in parseShortcutsJsonArray(root.asJsonArray)) {
                        loaded[item.trigger] = item
                    }
                }
            } catch (_: Exception) {
                // Keep empty map if unreadable rather than crashing IME.
            }
        }
        synchronized(lock) {
            shortcuts.clear()
            shortcuts.putAll(loaded)
        }
    }

    private fun saveAtomicLocked() {
        val file = storageFile ?: return
        try {
            file.parentFile?.mkdirs()
            val array = toJsonArray(shortcuts.values.toList())
            val json = GsonBuilder().disableHtmlEscaping().create().toJson(array)
            val tmpFile = File(file.parentFile, "${file.name}.tmp")
            tmpFile.writeText(json, Charsets.UTF_8)
            if (!tmpFile.renameTo(file)) {
                file.writeText(json, Charsets.UTF_8)
                tmpFile.delete()
            }
        } catch (_: Exception) {
            // Best-effort atomic persistence.
        }
    }

    companion object {
        const val SHORTCUTS_FILENAME = "text_shortcuts.json"

        fun normalizeTrigger(raw: String): String? {
            val trimmed = raw.trim()
            if (trimmed.isEmpty() || trimmed.any { it.isWhitespace() }) {
                return null
            }
            return if (trimmed.all { it.code < 128 }) {
                trimmed.lowercase()
            } else {
                normalizeBanglaPrecomposed(trimmed)
            }
        }

        fun cleanPhrases(rawPhrases: List<String>): List<String> {
            if (rawPhrases.isEmpty()) return emptyList()
            val unique = LinkedHashSet<String>(rawPhrases.size)
            for (phrase in rawPhrases) {
                val cleaned = phrase.trim()
                if (cleaned.isNotEmpty()) {
                    unique.add(cleaned)
                }
            }
            return unique.toList()
        }

        fun toJsonArray(list: List<TextShortcut>): JsonArray {
            val arr = JsonArray()
            for (item in list) {
                val norm = normalizeTrigger(item.trigger) ?: continue
                val phrases = cleanPhrases(item.phrases)
                if (phrases.isEmpty()) continue
                val obj = JsonObject()
                obj.addProperty("trigger", norm)
                val pArr = JsonArray()
                phrases.forEach { pArr.add(it) }
                obj.add("phrases", pArr)
                arr.add(obj)
            }
            return arr
        }

        fun parseShortcutsJsonArray(array: JsonArray): List<TextShortcut> {
            val parsed = ArrayList<TextShortcut>(array.size())
            for (el in array) {
                if (!el.isJsonObject) continue
                val obj = el.asJsonObject
                val triggerRaw = obj.get("trigger")?.takeIf { it.isJsonPrimitive }?.asString ?: continue
                val norm = normalizeTrigger(triggerRaw) ?: continue
                val pArr = obj.get("phrases")?.takeIf { it.isJsonArray }?.asJsonArray ?: continue
                val rawPhrases = ArrayList<String>(pArr.size())
                for (pEl in pArr) {
                    if (pEl.isJsonPrimitive) {
                        rawPhrases.add(pEl.asString)
                    }
                }
                val cleaned = cleanPhrases(rawPhrases)
                if (cleaned.isNotEmpty()) {
                    parsed.add(TextShortcut(norm, cleaned))
                }
            }
            return parsed
        }

        private fun normalizeBanglaPrecomposed(input: String): String {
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
}
