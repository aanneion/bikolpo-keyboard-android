package com.sajjadamin.bikolpo.core.typing

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OffensiveWordFilterTest {

    @Test
    fun filtersSuggestionsAndMasksVoiceOnlyWhenEnabled() {
        val sample = listOf("ভালো", "শালা", "fuck", "hello", "harami")

        // Disabled -> untouched
        assertEquals(sample, OffensiveWordFilter.filterSuggestions(sample, enabled = false))
        assertEquals("what the fuck!", OffensiveWordFilter.maskPhrase("what the fuck!", enabled = false))

        // Enabled -> removes offensive words and masks inner letters
        val filtered = OffensiveWordFilter.filterSuggestions(sample, enabled = true)
        assertEquals(listOf("ভালো", "hello"), filtered)
        assertFalse(filtered.contains("fuck"))
        assertFalse(filtered.contains("শালা"))

        assertEquals("what the f**k!", OffensiveWordFilter.maskPhrase("what the fuck!", enabled = true))
        assertTrue(OffensiveWordFilter.isOffensive("Fuck!"))
        assertTrue(OffensiveWordFilter.isOffensive("শালা"))
        assertFalse(OffensiveWordFilter.isOffensive("বাংলা"))
    }
}
