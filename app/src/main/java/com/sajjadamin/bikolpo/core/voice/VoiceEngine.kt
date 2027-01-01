package com.sajjadamin.bikolpo.core.voice

import com.google.gson.JsonArray
import com.google.gson.JsonParser
import com.sajjadamin.bikolpo.core.nativebridge.BikolpoNativeBridge
import com.sajjadamin.bikolpo.core.prefs.VoiceIsolationMode
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.util.concurrent.Executors

data class VoiceEventWord(
    val text: String,
    val join: Boolean
)

sealed class VoiceRecognitionEvent {
    data class Commit(val text: String, val joinFirst: Boolean) : VoiceRecognitionEvent()
    data class Partial(val text: String, val joinFirst: Boolean) : VoiceRecognitionEvent()
    data class EndOfUtterance(val atSeconds: Float, val probability: Float) : VoiceRecognitionEvent()
}

class VoiceEngine(
    /** When true (default), punctuation from the ASR model is kept and attached to the previous word. */
    private val keepPunctuation: Boolean = true
) {
    // Dedicated single-thread dispatcher keeps native voice threads pinned to big-core affinity.
    private val engineExecutor = Executors.newSingleThreadExecutor { runnable ->
        Thread(runnable, "bikolpo-voice").apply { isDaemon = true }
    }
    private val engineDispatcher = engineExecutor.asCoroutineDispatcher()
    private val mutex = Mutex()

    private var loadedLanguage: String? = null
    private var voiceHandle: Long = 0L
    private var sessionHandle: Long = 0L
    private var activeGeneration: Long = 0L
    private var currentIsolationMode: VoiceIsolationMode = VoiceIsolationMode.BALANCED

    suspend fun setIsolationMode(mode: VoiceIsolationMode) = withContext(engineDispatcher) {
        mutex.withLock {
            currentIsolationMode = mode
            if (voiceHandle != 0L) {
                BikolpoNativeBridge.nativeVoiceSetIsolationMode(voiceHandle, mode.value)
            }
        }
    }

    suspend fun startSession(
        language: String,
        voicePackPath: String,
        detectorPath: String,
        generation: Long = 0L,
        isolationMode: VoiceIsolationMode = currentIsolationMode
    ) = withContext(engineDispatcher) {
        mutex.withLock {
            currentIsolationMode = isolationMode
            closeSessionLocked()
            if (loadedLanguage != language || voiceHandle == 0L) {
                freeVoiceLocked()
                val threads = Runtime.getRuntime().availableProcessors().coerceIn(2, 4)
                voiceHandle = BikolpoNativeBridge.nativeVoiceLoad(voicePackPath, detectorPath, threads)
                loadedLanguage = language
            }
            BikolpoNativeBridge.nativeVoiceSetIsolationMode(voiceHandle, currentIsolationMode.value)
            activeGeneration = generation
            sessionHandle = BikolpoNativeBridge.nativeVoiceSessionNew(voiceHandle, language, 1)
        }
    }

    suspend fun restartSession(
        language: String,
        voicePackPath: String,
        detectorPath: String,
        generation: Long,
        isolationMode: VoiceIsolationMode = currentIsolationMode
    ) = startSession(language, voicePackPath, detectorPath, generation, isolationMode)

    suspend fun pushAudio(
        pcm: FloatArray,
        len: Int,
        generation: Long = activeGeneration
    ): List<VoiceRecognitionEvent> = withContext(engineDispatcher) {
        mutex.withLock {
            if (sessionHandle == 0L || len <= 0 || generation != activeGeneration) {
                return@withLock emptyList()
            }
            val rawJson = BikolpoNativeBridge.nativeVoiceSessionPush(sessionHandle, pcm, len)
            parseEvents(rawJson)
        }
    }

    suspend fun finishSession(): List<VoiceRecognitionEvent> = withContext(engineDispatcher) {
        mutex.withLock {
            if (sessionHandle == 0L) return@withLock emptyList()
            val rawJson = BikolpoNativeBridge.nativeVoiceSessionFinish(sessionHandle)
            BikolpoNativeBridge.nativeVoiceSessionFree(sessionHandle)
            sessionHandle = 0L
            parseEvents(rawJson)
        }
    }

    suspend fun cancelSession() = withContext(engineDispatcher) {
        mutex.withLock {
            closeSessionLocked()
        }
    }

    suspend fun unload() = withContext(engineDispatcher) {
        mutex.withLock {
            closeSessionLocked()
            freeVoiceLocked()
        }
    }

    suspend fun unloadLanguageIfLoaded(language: String) = withContext(engineDispatcher) {
        mutex.withLock {
            if (loadedLanguage == language) {
                closeSessionLocked()
                freeVoiceLocked()
            }
        }
    }

    fun release() {
        engineExecutor.execute {
            closeSessionLocked()
            freeVoiceLocked()
            engineExecutor.shutdown()
        }
    }

    private fun closeSessionLocked() {
        if (sessionHandle != 0L) {
            BikolpoNativeBridge.nativeVoiceSessionFree(sessionHandle)
            sessionHandle = 0L
        }
    }

    private fun freeVoiceLocked() {
        if (voiceHandle != 0L) {
            BikolpoNativeBridge.nativeVoiceFree(voiceHandle)
            voiceHandle = 0L
            loadedLanguage = null
        }
    }

    private fun parseEvents(rawJson: String): List<VoiceRecognitionEvent> {
        if (rawJson.isBlank()) return emptyList()
        return try {
            val array = JsonParser.parseString(rawJson).asJsonArray
            val events = ArrayList<VoiceRecognitionEvent>(array.size())
            for (el in array) {
                val obj = el.asJsonObject
                when (obj.get("type")?.asString) {
                    "commit" -> {
                        val words = parseWords(obj.getAsJsonArray("words"))
                        if (words.isNotEmpty()) {
                            events.add(VoiceRecognitionEvent.Commit(joinWords(words), words.first().join))
                        }
                    }
                    "partial" -> {
                        val open = parseWords(obj.getAsJsonArray("open"))
                        val tail = parseWords(obj.getAsJsonArray("tail"))
                        val combined = open + tail
                        if (combined.isEmpty()) {
                            events.add(VoiceRecognitionEvent.Partial("", joinFirst = false))
                        } else {
                            events.add(
                                VoiceRecognitionEvent.Partial(
                                    joinWords(combined),
                                    combined.first().join
                                )
                            )
                        }
                    }
                    "eou" -> {
                        val at = obj.get("at")?.asFloat ?: 0f
                        val p = obj.get("p")?.asFloat ?: 0f
                        events.add(VoiceRecognitionEvent.EndOfUtterance(at, p))
                    }
                }
            }
            events
        } catch (_: Exception) {
            emptyList()
        }
    }

    private fun parseWords(arr: JsonArray?): List<VoiceEventWord> {
        if (arr == null || arr.size() == 0) return emptyList()
        val list = ArrayList<VoiceEventWord>(arr.size())
        for (item in arr) {
            val obj = item.asJsonObject
            val rawText = obj.get("text")?.asString ?: continue
            val cleaned = if (keepPunctuation) keepPunctuationText(rawText) else stripAutoPunctuation(rawText)
            if (cleaned.isEmpty()) continue
            // Punctuation-only tokens attach to the previous word (no space before "।", "?", ",").
            val join = (obj.get("join")?.asBoolean ?: false) || isPunctuationOnly(cleaned)
            list.add(VoiceEventWord(text = cleaned, join = join))
        }
        return list
    }

    companion object {
        private val STRIP_ALWAYS = charArrayOf(
            '।', '॥', '.', ',', '?', '!', ';', ':', '—', '–',
            '"', '“', '”', '‘', '(', ')', '[', ']', '…', '«', '»'
        )
        private val MULTI_SPACE_REGEX = Regex("\\s{2,}")

        private fun isWordBodyChar(ch: Char): Boolean {
            if (ch.isLetterOrDigit()) return true
            val type = Character.getType(ch)
            return type == Character.NON_SPACING_MARK.toInt() ||
                type == Character.COMBINING_SPACING_MARK.toInt()
        }

        fun stripAutoPunctuation(raw: String): String {
            if (raw.isEmpty()) return ""
            val sb = StringBuilder(raw.length)
            for (i in raw.indices) {
                val ch = raw[i]
                if (ch in STRIP_ALWAYS) continue
                if (ch == '\'' || ch == '’' || ch == '-') {
                    val prevOk = i > 0 && isWordBodyChar(raw[i - 1])
                    val nextOk = i < raw.lastIndex && isWordBodyChar(raw[i + 1])
                    if (prevOk && nextOk) {
                        sb.append(ch)
                    }
                    continue
                }
                sb.append(ch)
            }
            return MULTI_SPACE_REGEX.replace(sb.toString(), " ").trim()
        }

        private val PUNCT_CHARS = "।॥.,?!;:"

        private fun isPunctuationOnly(text: String): Boolean =
            text.isNotEmpty() && text.all { it in PUNCT_CHARS }

        /**
         * Keeps sentence punctuation (।, ?, !, ., ,) and removes only quotes/brackets and
         * stray dashes. Spaces before punctuation are removed and repeated marks collapsed.
         */
        fun keepPunctuationText(raw: String): String {
            if (raw.isEmpty()) return ""
            val cleaned = raw
                .replace(Regex("[\"“”‘’()\\[\\]«»…—–]"), "")
                .replace(Regex("\\s+([।॥.,?!;:])"), "$1")
                .replace(Regex("([।॥.,?!;:])\\1+"), "$1")
            return MULTI_SPACE_REGEX.replace(cleaned, " ").trim()
        }

        fun joinWords(words: List<VoiceEventWord>): String {
            if (words.isEmpty()) return ""
            val sb = StringBuilder()
            for (w in words) {
                if (w.text.isEmpty()) continue
                if (sb.isNotEmpty() && !w.join && !sb.last().isWhitespace()) {
                    sb.append(' ')
                }
                sb.append(w.text)
            }
            return sb.toString()
        }
    }
}
