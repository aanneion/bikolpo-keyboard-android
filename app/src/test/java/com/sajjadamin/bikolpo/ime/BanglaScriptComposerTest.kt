package com.sajjadamin.bikolpo.ime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BanglaScriptComposerTest {

    @Test
    fun generatesCombinedKarFolaOptionsForConsonants() {
        assertTrue(BanglaScriptComposer.isBengaliConsonant('ক'))
        assertTrue(BanglaScriptComposer.isBengaliConsonant('\u09DC'))
        assertFalse(BanglaScriptComposer.isBengaliConsonant('আ'))
        assertFalse(BanglaScriptComposer.isBengaliConsonant('া'))
        assertFalse(BanglaScriptComposer.isBengaliConsonant(' '))

        val options = BanglaScriptComposer.buildStripOptions('ক')
        assertTrue(options.all { it.isCombinedForm })
        assertTrue(options.any { it.display == "কা" && it.insertText == "া" })
        assertTrue(options.any { it.display == "কি" && it.insertText == "ি" })
        assertTrue(options.any { it.display == "ক্য" && it.insertText == "\u09CD\u09AF" })
        assertTrue(options.any { it.display == "ক্র" && it.insertText == "\u09CD\u09B0" })
        assertTrue(options.any { it.display == "কং" && it.insertText == "ং" })
    }

    @Test
    fun hasantaFormsValidBengaliConjuncts() {
        val formed = BanglaScriptComposer.applyHasantaConjunct("ক\u09CD", "ষ")
        assertEquals("ক্ষ", formed)

        val jophola = BanglaScriptComposer.applyHasantaConjunct("ক\u09CD", "য")
        assertEquals("ক্য", jophola)
    }

    @Test
    fun idleOrNonConsonantStripShowsIndependentVowelsAndSigns() {
        val idle = BanglaScriptComposer.buildStripOptions(null)
        assertTrue(idle.none { it.isCombinedForm })
        assertTrue(idle.any { it.display == "অ" })
        assertTrue(idle.any { it.display == "আ" })
        assertTrue(idle.any { it.display == "ি" })

        val afterSpace = BanglaScriptComposer.buildStripOptions(' ')
        assertEquals(idle, afterSpace)
    }
}
