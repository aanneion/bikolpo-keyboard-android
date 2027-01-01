package com.sajjadamin.bikolpo.core.typing

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BanglaTypingEngineTest {

    private class FakeTypingBackend : BanglaTypingBackend {
        val learned = mutableListOf<Pair<String, String>>()
        val learnedHindi = mutableListOf<Pair<String, String>>()
        val learnedUrdu = mutableListOf<Pair<String, String>>()
        val learnedSequences = mutableListOf<List<String>>()
        val learnedCorrections = mutableListOf<List<String>>()
        val lastInputs = mutableListOf<String>()
        var flushed = false
        var reloaded = false
        var cleared = false
        var freed = false

        override fun create(dataDir: String): Long = 42L

        override fun suggestJson(handle: Long, asciiInput: String): String {
            lastInputs.add(asciiInput)
            return when (asciiInput) {
                "a" -> """["আ","অ"]"""
                "am" -> """["আম","আমাদের"]"""
                "ami" -> """["আমি","আমই"]"""
                "T" -> """["ট","ত"]"""
                "Ta" -> """["টা","তা"]"""
                "Tak" -> """["টাক"]"""
                "Taka" -> """["টাকা"]"""
                "sesh" -> """["সেস","শেষ"]"""
                else -> """["$asciiInput"]"""
            }
        }

        override fun predictBanglaJson(handle: Long, banglaPrefix: String): String {
            return when (banglaPrefix) {
                "বাং" -> """["বাংলা","বাংলাদেশ"]"""
                "বিক" -> """["বিকল্প","বিকাল"]"""
                else -> "[]"
            }
        }

        override fun suggestHindiJson(handle: Long, asciiInput: String): String {
            lastInputs.add(asciiInput)
            return when (asciiInput) {
                "n" -> """["न"]"""
                "nam" -> """["नम","नाम"]"""
                "namaste" -> """["नमस्ते"]"""
                "hindi" -> """["हिन्दी","हिंदी"]"""
                else -> "[]"
            }
        }

        override fun learnHindi(handle: Long, asciiInput: String, chosenWord: String) {
            learnedHindi.add(asciiInput to chosenWord)
        }

        override fun suggestUrduJson(handle: Long, asciiInput: String): String {
            lastInputs.add(asciiInput)
            return when (asciiInput) {
                "s" -> """["س"]"""
                "shukr" -> """["شکریہ","شکر"]"""
                "shukriya" -> """["شکریہ"]"""
                "inshallah" -> """["انشاءاللہ","ان شاء اللہ"]"""
                else -> "[]"
            }
        }

        override fun learnUrdu(handle: Long, asciiInput: String, chosenWord: String) {
            learnedUrdu.add(asciiInput to chosenWord)
        }

        override fun suggestEnglishJson(
            handle: Long,
            currentWord: String,
            prevWordsJson: String
        ): String {
            return when {
                currentWord == "tomor" -> """["tomorrow"]"""
                currentWord == "dont" -> """["don't"]"""
                currentWord.isEmpty() && prevWordsJson.contains("call") -> """["tomorrow","me"]"""
                else -> "[]"
            }
        }

        override fun predictNextJson(
            handle: Long,
            prev3: String,
            prev2: String,
            prev1: String,
            language: String
        ): String {
            return when {
                language == "bn" && prev3 == "আমি" && prev2 == "এখন" && prev1 == "বাসায়" -> """["পৌঁছেছি"]"""
                language == "bn" && prev1 == "আমি" -> """["ভালো","এখন"]"""
                language == "en" && prev1.equals("Thank", ignoreCase = true) -> """["you"]"""
                else -> "[]"
            }
        }

        override fun learn(handle: Long, asciiInput: String, chosenWord: String) {
            learned.add(asciiInput to chosenWord)
        }

        override fun learnSequence(
            handle: Long,
            prev3: String,
            prev2: String,
            prev1: String,
            nextWord: String,
            language: String
        ) {
            learnedSequences.add(listOf(prev3, prev2, prev1, nextWord, language))
        }

        override fun correctWordJson(
            handle: Long,
            word: String,
            prev3: String,
            prev2: String,
            prev1: String,
            language: String
        ): String {
            return when {
                word == "বাত" && prev1 == "আমি" -> """["ভাত","বাদ","বাট"]"""
                word == "there" -> """["their","they're"]"""
                else -> "[]"
            }
        }

        override fun learnCorrection(
            handle: Long,
            originalWord: String,
            chosenWord: String,
            prev3: String,
            prev2: String,
            prev1: String,
            language: String
        ) {
            learnedCorrections.add(listOf(originalWord, chosenWord, prev3, prev2, prev1, language))
        }

        override fun flush(handle: Long) {
            flushed = true
        }

        override fun exportProfile(handle: Long): String =
            """{"schema_version":2,"typing_preferences":{"hindi_selections":{"hindi":"हिंदी"}},"urdu_typing_preferences":{"inshallah":"ان شاء اللہ"},"next_word_by_language":{}}"""

        override fun importProfileJson(handle: Long, payload: String, merge: Boolean): String =
            if (payload.contains("schema_version")) {
                """{"ok":true,"typing_prefs_count":2,"next_word_contexts_count":3}"""
            } else {
                """{"ok":false,"error":"Could not read this backup file"}"""
            }

        override fun reloadLearned(handle: Long) {
            reloaded = true
        }

        override fun clearLearned(handle: Long) {
            cleared = true
        }

        override fun free(handle: Long) {
            freed = true
        }
    }

    @Test
    fun composingBufferHandlesPushBackspaceShiftCaseAndCommit() {
        val backend = FakeTypingBackend()
        val engine = BanglaTypingEngine("", backend)
        val composing = PhoneticComposingBuffer(engine)

        assertFalse(composing.state().isActive)

        // Character push & backspace
        assertEquals("আ", composing.pushChar('a').topCandidate)
        assertEquals("আম", composing.pushChar('m').topCandidate)
        assertEquals("আমি", composing.pushChar('i').topCandidate)
        assertEquals("আম", composing.popChar().topCandidate)
        assertEquals("আম", composing.commitTopOrClear())
        assertFalse(composing.state().isActive)
        assertNull(composing.commitTopOrClear())

        // Shift uppercase preservation (T -> ট)
        assertEquals("ট", composing.pushChar('T').topCandidate)
        assertEquals("টা", composing.pushChar('a').topCandidate)
        assertEquals("টাক", composing.pushChar('k').topCandidate)
        assertEquals("টাকা", composing.pushChar('a').topCandidate)
        assertEquals("Taka", composing.state().asciiBuffer)
        assertTrue(backend.lastInputs.contains("Taka"))
        assertEquals("টাকা", composing.commitTopOrClear())

        // Candidate selection learns preference and clears buffer
        composing.pushChar('s')
        composing.pushChar('e')
        composing.pushChar('s')
        composing.pushChar('h')
        assertEquals("শেষ", composing.commitCandidate("শেষ"))
        assertFalse(composing.state().isActive)
        assertEquals(listOf("sesh" to "শেষ"), backend.learned)

        // Bangla script prefix prediction
        assertEquals(listOf("বাংলা", "বাংলাদেশ"), engine.predictBanglaWord("বাং"))
        assertEquals(emptyList<String>(), engine.predictBanglaWord("   "))

        // Next-word prediction (including 4-gram), sequence learning, export/import & reset
        assertEquals(listOf("ভালো", "এখন"), engine.predictNextWord("", "", "আমি", "bn"))
        assertEquals(listOf("পৌঁছেছি"), engine.predictNextWord("আমি", "এখন", "বাসায়", "bn"))
        assertEquals(listOf("you"), engine.predictNextWord("", "", "Thank", "en"))
        engine.recordNextWord("আমি", "এখন", "আজকে", "মিটিং", "bn")
        assertEquals(listOf(listOf("আমি", "এখন", "আজকে", "মিটিং", "bn")), backend.learnedSequences)

        // Pick-to-Fix correction lookup & learning
        assertEquals(listOf("ভাত", "বাদ", "বাট"), engine.suggestCorrections("বাত", "", "", "আমি", "bn"))
        assertEquals(listOf("their", "they're"), engine.suggestCorrections("there", "", "", "", "en"))
        assertEquals(emptyList<String>(), engine.suggestCorrections("   ", "", "", "", "bn"))
        engine.learnCorrection("বাত", "ভাত", "", "", "আমি", "bn")
        assertEquals(listOf(listOf("বাত", "ভাত", "", "", "আমি", "bn")), backend.learnedCorrections)

        val exported = engine.exportProfile()
        assertTrue(exported.contains("schema_version"))
        assertTrue(exported.contains("urdu_typing_preferences"))
        assertTrue(exported.contains("hindi_selections"))
        val okImport = engine.importProfile(exported, merge = true)
        assertTrue(okImport.ok)
        assertEquals(2, okImport.typingPrefsCount)
        assertEquals(3, okImport.nextWordContextsCount)
        assertFalse(engine.importProfile("invalid", merge = false).ok)

        engine.flush()
        assertTrue(backend.flushed)
        engine.reloadLearned()
        assertTrue(backend.reloaded)
        engine.clearLearnedWords()
        assertTrue(backend.cleared)

        // Hindi phonetic wrapper & PhoneticComposingBuffer ("hi" mode)
        assertEquals(listOf("नमस्ते"), engine.suggestHindi("namaste"))
        composing.setLanguage("hi")
        assertEquals("hi", composing.currentLanguage())
        assertEquals("नमस्ते", composing.pushChar('n').let {
            "namaste".drop(1).forEach { c -> composing.pushChar(c) }
            composing.state().topCandidate
        })
        assertEquals("न", composing.let {
            composing.clear()
            composing.pushChar('n').topCandidate
        })
        assertEquals("", composing.popChar().asciiBuffer)
        "hindi".forEach { composing.pushChar(it) }
        assertEquals("हिंदी", composing.commitCandidate("हिंदी"))
        assertEquals(listOf("hindi" to "हिंदी"), backend.learnedHindi)

        // Urdu phonetic wrapper & PhoneticComposingBuffer ("ur" mode)
        assertEquals(listOf("شکریہ"), engine.suggestUrdu("shukriya"))
        composing.setLanguage("ur")
        assertEquals("ur", composing.currentLanguage())
        assertEquals("شکریہ", composing.pushChar('s').let {
            "hukriya".forEach { c -> composing.pushChar(c) }
            composing.state().topCandidate
        })
        assertEquals("شکریہ", composing.let {
            composing.clear()
            "shukr".forEach { c -> composing.pushChar(c) }
            composing.state().topCandidate
        })
        assertEquals("شکریہ", composing.commitTopOrClear())
        assertFalse(composing.state().isActive)
        "inshallah".forEach { composing.pushChar(it) }
        assertEquals("ان شاء اللہ", composing.commitCandidate("ان شاء اللہ"))
        assertEquals(listOf("inshallah" to "ان شاء اللہ"), backend.learnedUrdu)

        // English typing suggestion wrapper
        assertEquals(listOf("tomorrow"), engine.suggestEnglish("tomor"))
        assertEquals(listOf("don't"), engine.suggestEnglish("dont"))
        assertEquals(listOf("tomorrow", "me"), engine.suggestEnglish("", listOf("I", "will", "call")))

        engine.close()
        assertTrue(backend.freed)
    }
}
