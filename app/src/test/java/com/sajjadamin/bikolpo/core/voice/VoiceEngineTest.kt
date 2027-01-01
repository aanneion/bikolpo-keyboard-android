package com.sajjadamin.bikolpo.core.voice

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceEngineTest {

    @Test
    fun stripsAutoPunctuationWhilePreservingInternalHyphensAndApostrophes() {
        assertEquals("আমি বাংলায় কথা বলি", VoiceEngine.stripAutoPunctuation("আমি বাংলায় কথা বলি।"))
        assertEquals("don't stop", VoiceEngine.stripAutoPunctuation("don't, stop!"))
        assertEquals("it’s well-known", VoiceEngine.stripAutoPunctuation("“it’s well-known?”"))
        assertEquals("হ্যালো", VoiceEngine.stripAutoPunctuation("—হ্যালো..."))
        assertEquals("", VoiceEngine.stripAutoPunctuation("।.,?!—"))
    }

    @Test
    fun joinsWordsWithJoinFlagCorrectly() {
        val words = listOf(
            VoiceEventWord("hello", join = false),
            VoiceEventWord("world", join = false),
            VoiceEventWord("'s", join = true)
        )
        assertEquals("hello world's", VoiceEngine.joinWords(words))
    }

    @Test
    fun pushAudioDropsStaleGenerationEventsWithoutSession() = runBlocking {
        val engine = VoiceEngine()
        val stale = engine.pushAudio(FloatArray(16), 16, generation = 99L)
        assertTrue(stale.isEmpty())
        engine.release()
    }
}
