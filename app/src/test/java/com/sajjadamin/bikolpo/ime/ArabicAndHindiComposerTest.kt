package com.sajjadamin.bikolpo.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ArabicAndHindiComposerTest {

    @Test
    fun arabicHarakatComposerGeneratesSingleAndShaddaDoubleMarkOptions() {
        assertTrue(ArabicHarakatComposer.isArabicLetter('ب'))
        assertTrue(ArabicHarakatComposer.isArabicLetter('ا'))
        assertFalse(ArabicHarakatComposer.isArabicLetter(' '))
        assertFalse(ArabicHarakatComposer.isArabicLetter('\u064E'))

        val single = ArabicHarakatComposer.buildStripOptions("كب")
        assertEquals(9, single.size)
        assertTrue(single.all { it.isCombinedForm })
        assertTrue(single.any { it.display == "ب\u064E" && it.insertText == "\u064E" })
        assertTrue(single.any { it.display == "ب\u0651" && it.insertText == "\u0651" })

        val afterShadda = ArabicHarakatComposer.buildStripOptions("كب\u0651")
        assertEquals(6, afterShadda.size)
        assertTrue(afterShadda.all { it.isCombinedForm })
        assertTrue(afterShadda.any { it.display == "ب\u0651\u064E" && it.insertText == "\u064E" })
        assertTrue(afterShadda.any { it.display == "ب\u0651\u0650" && it.insertText == "\u0650" })

        assertTrue(ArabicHarakatComposer.buildStripOptions("").isEmpty())
        assertTrue(ArabicHarakatComposer.buildStripOptions("ك ").isEmpty())
        assertTrue(ArabicHarakatComposer.buildStripOptions("ب\u064E").isEmpty())
    }

    @Test
    fun hindiScriptComposerGeneratesMatraOptionsHalantAndIdleVowels() {
        assertTrue(HindiScriptComposer.isDevanagariConsonant('क'))
        assertTrue(HindiScriptComposer.isDevanagariConsonant('ह'))
        assertFalse(HindiScriptComposer.isDevanagariConsonant('अ'))
        assertFalse(HindiScriptComposer.isDevanagariConsonant('ा'))

        val consonantOpts = HindiScriptComposer.buildStripOptions('क')
        assertEquals(13, consonantOpts.size)
        assertTrue(consonantOpts.all { it.isCombinedForm })
        assertTrue(consonantOpts.any { it.display == "का" && it.insertText == "ा" })
        assertTrue(consonantOpts.any { it.display == "कि" && it.insertText == "ि" })
        assertTrue(consonantOpts.any { it.display == "कं" && it.insertText == "ं" })

        assertEquals("क्ष", HindiScriptComposer.applyHalantConjunct("क\u094D", "ष"))

        val idle = HindiScriptComposer.buildStripOptions(null)
        assertTrue(idle.none { it.isCombinedForm })
        assertTrue(idle.any { it.display == "अ" })
        assertTrue(idle.any { it.display == "आ" })
        assertEquals(idle, HindiScriptComposer.buildStripOptions(' '))
    }

    @Test
    fun smartBackspaceDeletesSingleDiacriticAndGraphemeClustersCleanly() {
        // Arabic Shadda + Fatha -> deletes only Fatha (1 code unit)
        assertEquals(1, BikolpoImeService.computeSmartBackspaceCount("ب\u0651\u064E"))
        // Arabic single Harakat -> 1 code unit
        assertEquals(1, BikolpoImeService.computeSmartBackspaceCount("ب\u0651"))
        // Bangla / Devanagari matra & halant -> 1 code unit
        assertEquals(1, BikolpoImeService.computeSmartBackspaceCount("কা"))
        assertEquals(1, BikolpoImeService.computeSmartBackspaceCount("कि"))
        assertEquals(1, BikolpoImeService.computeSmartBackspaceCount("ক\u09CD"))
        // Emoji surrogate pair -> 2 code units
        assertEquals(2, BikolpoImeService.computeSmartBackspaceCount("hi 😀"))
        // Regional indicator flag emoji -> 4 UTF-16 code units
        assertEquals(4, BikolpoImeService.computeSmartBackspaceCount("hi 🇧🇩"))
        // Emoji with skin-tone modifier -> 4 UTF-16 code units
        assertEquals(4, BikolpoImeService.computeSmartBackspaceCount("ok 👍🏽"))
        // ZWJ family emoji -> 8 UTF-16 code units
        assertEquals(8, BikolpoImeService.computeSmartBackspaceCount("home 👨‍👩‍👧"))
    }
}
