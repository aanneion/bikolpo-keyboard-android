package com.sajjadamin.bikolpo.core.typing

import com.google.gson.Gson
import com.google.gson.JsonParser
import com.sajjadamin.bikolpo.core.nativebridge.BikolpoNativeBridge
import java.io.Closeable

interface BanglaTypingBackend {
    fun create(dataDir: String): Long
    fun suggestJson(handle: Long, asciiInput: String): String
    fun predictBanglaJson(handle: Long, banglaPrefix: String): String
    fun suggestHindiJson(handle: Long, asciiInput: String): String = "[]"
    fun learnHindi(handle: Long, asciiInput: String, chosenWord: String) {}
    fun suggestUrduJson(handle: Long, asciiInput: String): String = "[]"
    fun learnUrdu(handle: Long, asciiInput: String, chosenWord: String) {}
    fun suggestEnglishJson(handle: Long, currentWord: String, prevWordsJson: String): String = "[]"
    fun predictNextJson(
        handle: Long,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ): String
    fun learn(handle: Long, asciiInput: String, chosenWord: String)
    fun learnSequence(
        handle: Long,
        prev3: String,
        prev2: String,
        prev1: String,
        nextWord: String,
        language: String
    )
    fun correctWordJson(
        handle: Long,
        word: String,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ): String
    fun learnCorrection(
        handle: Long,
        originalWord: String,
        chosenWord: String,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    )
    fun flush(handle: Long)
    fun exportProfile(handle: Long): String
    fun importProfileJson(handle: Long, payload: String, merge: Boolean): String
    fun reloadLearned(handle: Long)
    fun clearLearned(handle: Long)
    fun free(handle: Long)
}

data class ProfileImportResult(
    val ok: Boolean,
    val typingPrefsCount: Int = 0,
    val nextWordContextsCount: Int = 0,
    val error: String? = null
)

private object NativeBanglaTypingBackend : BanglaTypingBackend {
    override fun create(dataDir: String): Long =
        BikolpoNativeBridge.nativeTypingCreate(dataDir)

    override fun suggestJson(handle: Long, asciiInput: String): String =
        BikolpoNativeBridge.nativeTypingSuggest(handle, asciiInput)

    override fun predictBanglaJson(handle: Long, banglaPrefix: String): String =
        BikolpoNativeBridge.nativeTypingPredictBangla(handle, banglaPrefix)

    override fun suggestHindiJson(handle: Long, asciiInput: String): String =
        BikolpoNativeBridge.nativeTypingSuggestHindi(handle, asciiInput)

    override fun learnHindi(handle: Long, asciiInput: String, chosenWord: String) {
        BikolpoNativeBridge.nativeTypingLearnHindi(handle, asciiInput, chosenWord)
    }

    override fun suggestUrduJson(handle: Long, asciiInput: String): String =
        BikolpoNativeBridge.nativeTypingSuggestUrdu(handle, asciiInput)

    override fun learnUrdu(handle: Long, asciiInput: String, chosenWord: String) {
        BikolpoNativeBridge.nativeTypingLearnUrdu(handle, asciiInput, chosenWord)
    }

    override fun suggestEnglishJson(handle: Long, currentWord: String, prevWordsJson: String): String =
        BikolpoNativeBridge.nativeTypingSuggestEnglish(handle, currentWord, prevWordsJson)

    override fun predictNextJson(
        handle: Long,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ): String = BikolpoNativeBridge.nativeTypingPredictNext(handle, prev3, prev2, prev1, language)

    override fun learn(handle: Long, asciiInput: String, chosenWord: String) {
        BikolpoNativeBridge.nativeTypingLearn(handle, asciiInput, chosenWord)
    }

    override fun learnSequence(
        handle: Long,
        prev3: String,
        prev2: String,
        prev1: String,
        nextWord: String,
        language: String
    ) {
        BikolpoNativeBridge.nativeTypingLearnSequence(handle, prev3, prev2, prev1, nextWord, language)
    }

    override fun correctWordJson(
        handle: Long,
        word: String,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ): String = BikolpoNativeBridge.nativeTypingCorrectWord(handle, word, prev3, prev2, prev1, language)

    override fun learnCorrection(
        handle: Long,
        originalWord: String,
        chosenWord: String,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ) {
        BikolpoNativeBridge.nativeTypingLearnCorrection(
            handle,
            originalWord,
            chosenWord,
            prev3,
            prev2,
            prev1,
            language
        )
    }

    override fun flush(handle: Long) {
        BikolpoNativeBridge.nativeTypingFlush(handle)
    }

    override fun exportProfile(handle: Long): String =
        BikolpoNativeBridge.nativeTypingExportProfile(handle)

    override fun importProfileJson(handle: Long, payload: String, merge: Boolean): String =
        BikolpoNativeBridge.nativeTypingImportProfile(handle, payload, merge)

    override fun reloadLearned(handle: Long) {
        BikolpoNativeBridge.nativeTypingReloadLearned(handle)
    }

    override fun clearLearned(handle: Long) {
        BikolpoNativeBridge.nativeTypingClearLearned(handle)
    }

    override fun free(handle: Long) {
        BikolpoNativeBridge.nativeTypingFree(handle)
    }
}

class BanglaTypingEngine(
    private val dataDir: String,
    private val backend: BanglaTypingBackend = NativeBanglaTypingBackend
) : Closeable {
    private val lock = Any()
    private var handle: Long = 0L

    fun ensureLoaded() {
        synchronized(lock) {
            ensureLoadedLocked()
        }
    }

    fun suggest(buffer: String): List<String> {
        if (buffer.isEmpty()) return emptyList()
        val rawJson = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return emptyList()
            backend.suggestJson(handle, buffer)
        }
        return parseSuggestionsJson(rawJson)
    }

    fun predictBanglaWord(prefix: String): List<String> {
        val trimmed = prefix.trim()
        if (trimmed.isEmpty()) return emptyList()
        val rawJson = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return emptyList()
            backend.predictBanglaJson(handle, trimmed)
        }
        return parseSuggestionsJson(rawJson)
    }

    fun predictNextWord(
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ): List<String> {
        if (prev1.isBlank()) return emptyList()
        val rawJson = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return emptyList()
            backend.predictNextJson(handle, prev3, prev2, prev1, language)
        }
        return parseSuggestionsJson(rawJson)
    }

    fun recordSelection(buffer: String, word: String) {
        if (word.isEmpty()) return
        synchronized(lock) {
            ensureLoadedLocked()
            if (handle != 0L) {
                backend.learn(handle, buffer, word)
            }
        }
    }

    fun recordNextWord(
        prev3: String,
        prev2: String,
        prev1: String,
        nextWord: String,
        language: String
    ) {
        if (prev1.isBlank() || nextWord.isBlank()) return
        synchronized(lock) {
            ensureLoadedLocked()
            if (handle != 0L) {
                backend.learnSequence(handle, prev3, prev2, prev1, nextWord, language)
            }
        }
    }

    fun suggestCorrections(
        word: String,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ): List<String> {
        val trimmed = word.trim()
        if (trimmed.isEmpty()) return emptyList()
        val rawJson = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return emptyList()
            backend.correctWordJson(handle, trimmed, prev3, prev2, prev1, language)
        }
        return parseSuggestionsJson(rawJson)
    }

    fun learnCorrection(
        originalWord: String,
        chosenWord: String,
        prev3: String,
        prev2: String,
        prev1: String,
        language: String
    ) {
        val orig = originalWord.trim()
        val chosen = chosenWord.trim()
        if (orig.isEmpty() || chosen.isEmpty() || orig == chosen) return
        synchronized(lock) {
            ensureLoadedLocked()
            if (handle != 0L) {
                backend.learnCorrection(handle, orig, chosen, prev3, prev2, prev1, language)
            }
        }
    }

    fun flush() {
        synchronized(lock) {
            if (handle != 0L) {
                backend.flush(handle)
            }
        }
    }

    fun suggestHindi(asciiInput: String): List<String> {
        if (asciiInput.isEmpty()) return emptyList()
        val rawJson = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return emptyList()
            backend.suggestHindiJson(handle, asciiInput)
        }
        return parseSuggestionsJson(rawJson)
    }

    fun recordHindiSelection(asciiInput: String, chosenWord: String) {
        if (asciiInput.isEmpty() || chosenWord.isEmpty()) return
        synchronized(lock) {
            ensureLoadedLocked()
            if (handle != 0L) {
                backend.learnHindi(handle, asciiInput, chosenWord)
            }
        }
    }

    fun suggestUrdu(asciiInput: String): List<String> {
        if (asciiInput.isEmpty()) return emptyList()
        val rawJson = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return emptyList()
            backend.suggestUrduJson(handle, asciiInput)
        }
        return parseSuggestionsJson(rawJson)
    }

    fun recordUrduSelection(asciiInput: String, chosenWord: String) {
        if (asciiInput.isEmpty() || chosenWord.isEmpty()) return
        synchronized(lock) {
            ensureLoadedLocked()
            if (handle != 0L) {
                backend.learnUrdu(handle, asciiInput, chosenWord)
            }
        }
    }

    fun suggestEnglish(
        currentWord: String,
        prevWords: List<String> = emptyList()
    ): List<String> {
        val prevJson = if (prevWords.isEmpty()) {
            "[]"
        } else {
            EN_GSON.toJson(prevWords.filter { it.isNotBlank() }.takeLast(3))
        }
        val rawJson = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return emptyList()
            backend.suggestEnglishJson(handle, currentWord, prevJson)
        }
        return parseSuggestionsJson(rawJson)
    }

    companion object {
        private val EN_GSON = Gson()
    }

    fun exportProfile(): String {
        return synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) "{}" else backend.exportProfile(handle)
        }
    }

    fun importProfile(payload: String, merge: Boolean): ProfileImportResult {
        val raw = synchronized(lock) {
            ensureLoadedLocked()
            if (handle == 0L) return ProfileImportResult(ok = false, error = "Unavailable")
            backend.importProfileJson(handle, payload, merge)
        }
        return try {
            val obj = JsonParser.parseString(raw).asJsonObject
            val ok = obj.get("ok")?.asBoolean == true
            if (ok) {
                ProfileImportResult(
                    ok = true,
                    typingPrefsCount = obj.get("typing_prefs_count")?.asInt ?: 0,
                    nextWordContextsCount = obj.get("next_word_contexts_count")?.asInt ?: 0
                )
            } else {
                ProfileImportResult(
                    ok = false,
                    error = obj.get("error")?.asString ?: "Could not read this backup file"
                )
            }
        } catch (_: Exception) {
            ProfileImportResult(ok = false, error = "Could not read this backup file")
        }
    }

    fun reloadLearned() {
        synchronized(lock) {
            ensureLoadedLocked()
            if (handle != 0L) {
                backend.reloadLearned(handle)
            }
        }
    }

    fun clearLearnedWords() {
        synchronized(lock) {
            ensureLoadedLocked()
            if (handle != 0L) {
                backend.clearLearned(handle)
            }
        }
    }

    override fun close() {
        synchronized(lock) {
            if (handle != 0L) {
                backend.free(handle)
                handle = 0L
            }
        }
    }

    private fun ensureLoadedLocked() {
        if (handle == 0L) {
            handle = backend.create(dataDir)
        }
    }

    private fun parseSuggestionsJson(rawJson: String): List<String> {
        if (rawJson.isBlank() || rawJson == "[]") return emptyList()
        return try {
            val array = JsonParser.parseString(rawJson).asJsonArray
            val results = ArrayList<String>(array.size())
            for (el in array) {
                if (el.isJsonPrimitive) {
                    val value = el.asString
                    if (value.isNotEmpty()) {
                        results.add(value)
                    }
                }
            }
            results
        } catch (_: Exception) {
            emptyList()
        }
    }
}

data class TypingComposingState(
    val asciiBuffer: String = "",
    val candidates: List<String> = emptyList()
) {
    val topCandidate: String get() = candidates.firstOrNull().orEmpty()
    val isActive: Boolean get() = asciiBuffer.isNotEmpty()
}

class PhoneticComposingBuffer(
    private val engine: BanglaTypingEngine,
    private var language: String = "bn"
) {
    private val buffer = StringBuilder()
    private var currentCandidates: List<String> = emptyList()

    fun setLanguage(lang: String) {
        val norm = when (lang) {
            "hi" -> "hi"
            "ur" -> "ur"
            else -> "bn"
        }
        if (language != norm) {
            clear()
            language = norm
        }
    }

    fun currentLanguage(): String = language

    fun state(): TypingComposingState = TypingComposingState(
        asciiBuffer = buffer.toString(),
        candidates = currentCandidates
    )

    fun pushChar(ch: Char): TypingComposingState {
        buffer.append(ch)
        currentCandidates = suggestForLanguage(buffer.toString())
        return state()
    }

    fun popChar(): TypingComposingState {
        if (buffer.isNotEmpty()) {
            buffer.deleteCharAt(buffer.length - 1)
        }
        currentCandidates = if (buffer.isEmpty()) {
            emptyList()
        } else {
            suggestForLanguage(buffer.toString())
        }
        return state()
    }

    fun commitTopOrClear(): String? {
        if (buffer.isEmpty()) return null
        val top = currentCandidates.firstOrNull()
        clear()
        return top
    }

    fun commitCandidate(chosenWord: String): String {
        val raw = buffer.toString()
        if (raw.isNotEmpty() && chosenWord.isNotEmpty()) {
            when (language) {
                "hi" -> engine.recordHindiSelection(raw, chosenWord)
                "ur" -> engine.recordUrduSelection(raw, chosenWord)
                else -> engine.recordSelection(raw, chosenWord)
            }
        }
        clear()
        return chosenWord
    }

    fun clear() {
        buffer.clear()
        currentCandidates = emptyList()
    }

    private fun suggestForLanguage(input: String): List<String> =
        when (language) {
            "hi" -> engine.suggestHindi(input)
            "ur" -> engine.suggestUrdu(input)
            else -> engine.suggest(input)
        }
}
