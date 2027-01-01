package com.sajjadamin.bikolpo.ime

import android.text.InputType
import android.view.inputmethod.EditorInfo
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class BikolpoImeFormattingTest {

    @Test
    fun multilineDoneOrNoEnterActionResolvesToReturn() {
        val multilineDone = BikolpoImeService.resolveEffectiveImeAction(
            imeOptions = EditorInfo.IME_ACTION_DONE,
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
        )
        assertEquals(EditorInfo.IME_ACTION_NONE, multilineDone)

        val noEnterDone = BikolpoImeService.resolveEffectiveImeAction(
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_ENTER_ACTION,
            inputType = InputType.TYPE_CLASS_TEXT
        )
        assertEquals(EditorInfo.IME_ACTION_NONE, noEnterDone)

        val singleLineDone = BikolpoImeService.resolveEffectiveImeAction(
            imeOptions = EditorInfo.IME_ACTION_DONE,
            inputType = InputType.TYPE_CLASS_TEXT
        )
        assertEquals(EditorInfo.IME_ACTION_DONE, singleLineDone)

        val multilineSend = BikolpoImeService.resolveEffectiveImeAction(
            imeOptions = EditorInfo.IME_ACTION_SEND,
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE
        )
        assertEquals(EditorInfo.IME_ACTION_SEND, multilineSend)
    }

    @Test
    fun leadingSpaceRulesHandleEmptyNewlineExistingSpaceAndMidSentence() {
        assertFalse(BikolpoImeService.needsLeadingSpace(null))
        assertFalse(BikolpoImeService.needsLeadingSpace(""))
        assertFalse(BikolpoImeService.needsLeadingSpace("\n"))
        assertFalse(BikolpoImeService.needsLeadingSpace("hello "))
        assertFalse(BikolpoImeService.needsLeadingSpace("hello\u00A0"))
        assertFalse(BikolpoImeService.needsLeadingSpace("("))
        assertTrue(BikolpoImeService.needsLeadingSpace("hello"))
        assertTrue(BikolpoImeService.needsLeadingSpace("আমি"))
        assertFalse(BikolpoImeService.needsLeadingSpace("hello", joinFirst = true))

        assertEquals("আমি", BikolpoImeService.formatWithLeadingSpace("", "  আমি"))
        assertEquals("বাংলা", BikolpoImeService.formatWithLeadingSpace("\n", " বাংলা"))
        assertEquals("world", BikolpoImeService.formatWithLeadingSpace("hello ", " world"))
        assertEquals(" world", BikolpoImeService.formatWithLeadingSpace("hello", "world"))
    }

    @Test
    fun extractsTrailingBanglaWordCleanlyForReplacement() {
        assertEquals("", BikolpoImeService.extractTrailingBanglaWord(null))
        assertEquals("", BikolpoImeService.extractTrailingBanglaWord(""))
        assertEquals("", BikolpoImeService.extractTrailingBanglaWord("আমি "))
        assertEquals("", BikolpoImeService.extractTrailingBanglaWord("হ্যালো।"))
        assertEquals("", BikolpoImeService.extractTrailingBanglaWord("১২৩"))
        assertEquals("", BikolpoImeService.extractTrailingBanglaWord("bangla"))
        assertEquals("বাং", BikolpoImeService.extractTrailingBanglaWord("বাং"))
        assertEquals("বাং", BikolpoImeService.extractTrailingBanglaWord("আমি বাং"))
        assertEquals("পড়া", BikolpoImeService.extractTrailingBanglaWord("আমি প্রতিদিন পড়া"))
        assertEquals("বিক", BikolpoImeService.extractTrailingBanglaWord("Hello, বিক"))
    }

    @Test
    fun extractsPreviousWordsBeforeCursorAcrossSpacesAndPunctuation() {
        assertEquals(Triple("", "", ""), BikolpoImeService.extractPreviousWordsForPrediction(null))
        assertEquals(Triple("", "", ""), BikolpoImeService.extractPreviousWordsForPrediction(""))
        assertEquals(Triple("", "", ""), BikolpoImeService.extractPreviousWordsForPrediction("   "))
        assertEquals(Triple("", "", ""), BikolpoImeService.extractPreviousWordsForPrediction("আমি"))
        assertEquals(Triple("", "", "আমি"), BikolpoImeService.extractPreviousWordsForPrediction("আমি "))
        assertEquals(Triple("", "আমি", "ভালো"), BikolpoImeService.extractPreviousWordsForPrediction("আমি ভালো "))
        assertEquals(
            Triple("আমি", "এখন", "বাসায়"),
            BikolpoImeService.extractPreviousWordsForPrediction("আমি এখন বাসায় ")
        )
        assertEquals(
            Triple("আমি", "এখন", "বাসায়"),
            BikolpoImeService.extractPreviousWordsForPrediction("আগে কী হয়েছিল। আমি এখন বাসায় ")
        )
        assertEquals(Triple("", "", ""), BikolpoImeService.extractPreviousWordsForPrediction("আমি ভালো। "))
        assertEquals(Triple("", "", ""), BikolpoImeService.extractPreviousWordsForPrediction("Hello world. "))
        assertEquals(Triple("", "", ""), BikolpoImeService.extractPreviousWordsForPrediction("First line\n"))
        assertEquals(Triple("", "How", "are"), BikolpoImeService.extractPreviousWordsForPrediction("Hello! How are "))
        assertEquals(Triple("I", "will", "let"), BikolpoImeService.extractPreviousWordsForPrediction("Done. I will let "))
    }

    @Test
    fun sensitiveAndPasswordFieldsBlockPersonalizedLearning() {
        assertFalse(
            BikolpoImeService.isPersonalizedLearningBlocked(
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT
            )
        )
        assertTrue(
            BikolpoImeService.isPersonalizedLearningBlocked(
                imeOptions = EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING,
                inputType = InputType.TYPE_CLASS_TEXT
            )
        )
        assertTrue(
            BikolpoImeService.isPersonalizedLearningBlocked(
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            )
        )
        assertTrue(
            BikolpoImeService.isPersonalizedLearningBlocked(
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            )
        )
        assertTrue(
            BikolpoImeService.isPersonalizedLearningBlocked(
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
            )
        )
        assertTrue(
            BikolpoImeService.isPersonalizedLearningBlocked(
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_VARIATION_PASSWORD
            )
        )
    }

    @Test
    fun autoCapitalizationRespectsLanguageContextAndSensitiveFields() {
        // Disabled by default
        assertFalse(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = false,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT,
                textBeforeCursor = ""
            )
        )

        // Never in Bangla mode
        assertFalse(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "bn",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT,
                textBeforeCursor = ""
            )
        )

        // Enabled in EN at start, after newline, and after sentence punctuation + space
        assertTrue(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT,
                textBeforeCursor = ""
            )
        )
        assertTrue(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT,
                textBeforeCursor = "Hello\n"
            )
        )
        assertTrue(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT,
                textBeforeCursor = "Hello. "
            )
        )
        assertTrue(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT,
                textBeforeCursor = "Really? "
            )
        )

        // Not mid-sentence or mid-word
        assertFalse(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT,
                textBeforeCursor = "Hello "
            )
        )

        // Never in password, email, or URI fields
        assertFalse(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD,
                textBeforeCursor = ""
            )
        )
        assertFalse(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
                textBeforeCursor = ""
            )
        )
        assertFalse(
            BikolpoImeService.shouldAutoCapitalize(
                enabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI,
                textBeforeCursor = ""
            )
        )
    }

    @Test
    fun doubleSpacePunctuationTriggersOnlyAfterWordAndSingleSpace() {
        assertTrue(BikolpoImeService.canTriggerDoubleSpacePunctuation("hello "))
        assertTrue(BikolpoImeService.canTriggerDoubleSpacePunctuation("আমি "))

        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation(null))
        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation(""))
        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation(" "))
        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation("hello"))
        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation("hello  "))
        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation("hello. "))
        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation("আমি। "))
        assertFalse(BikolpoImeService.canTriggerDoubleSpacePunctuation("hello, "))
    }

    @Test
    fun extractsTrailingNonWhitespaceTokenForShortcutMatching() {
        assertEquals("", BikolpoImeService.extractTrailingNonWhitespaceToken(null))
        assertEquals("", BikolpoImeService.extractTrailingNonWhitespaceToken(""))
        assertEquals("", BikolpoImeService.extractTrailingNonWhitespaceToken("hello "))
        assertEquals("hbd", BikolpoImeService.extractTrailingNonWhitespaceToken("hbd"))
        assertEquals("hbd", BikolpoImeService.extractTrailingNonWhitespaceToken("Wish you hbd"))
        assertEquals("@@", BikolpoImeService.extractTrailingNonWhitespaceToken("Email: @@"))
        assertEquals("কাবিএ", BikolpoImeService.extractTrailingNonWhitespaceToken("ভাই কাবিএ"))
    }

    @Test
    fun extractsWordAtCursorAccuratelyForPickToFix() {
        // End of Bangla word
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("বাত", beforeCount = 3, afterCount = 0),
            BikolpoImeService.extractWordAtCursor("আমি বাত", " খাই")
        )

        // Middle of Bangla word
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("বাত", beforeCount = 2, afterCount = 1),
            BikolpoImeService.extractWordAtCursor("আমি বা", "ত খাই")
        )

        // Start of English word right after space
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("there", beforeCount = 0, afterCount = 5),
            BikolpoImeService.extractWordAtCursor("Go ", "there now")
        )

        // Word-internal apostrophe preserved
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("they're", beforeCount = 4, afterCount = 3),
            BikolpoImeService.extractWordAtCursor("I think they", "'re ready")
        )

        // Highlighted single-word selection
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("wright", beforeCount = 0, afterCount = 0, isSelection = true),
            BikolpoImeService.extractWordAtCursor("You are ", " now", selectedText = "wright")
        )

        // Spaces, punctuation, multi-word selections, and numbers return null
        assertNull(BikolpoImeService.extractWordAtCursor("আমি ভাত ", "খাই".take(0)))
        assertNull(BikolpoImeService.extractWordAtCursor("আমি ভাত।", ""))
        assertNull(BikolpoImeService.extractWordAtCursor("১২৩৪", ""))
        assertNull(BikolpoImeService.extractWordAtCursor("1234", ""))
        assertNull(BikolpoImeService.extractWordAtCursor("", "", selectedText = "two words"))
    }

    @Test
    fun extractsWordsAndSentenceContextAcrossArabicUrduAndHindiScripts() {
        // Pick-to-Fix spans for Arabic, Urdu, Hindi
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("بالعالم", beforeCount = 4, afterCount = 3),
            BikolpoImeService.extractWordAtCursor("مرحبا بالع", "الم ")
        )
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("پاکستان", beforeCount = 7, afterCount = 0),
            BikolpoImeService.extractWordAtCursor("میرا پاکستان", " خوبصورت")
        )
        assertEquals(
            BikolpoImeService.Companion.ExtractedWordSpan("नमस्ते", beforeCount = 2, afterCount = 4),
            BikolpoImeService.extractWordAtCursor("अरे नम", "स्ते दोस्त")
        )

        // Digits in Arabic, Urdu, and Devanagari should be ignored as words
        assertNull(BikolpoImeService.extractWordAtCursor("١٢٣", ""))
        assertNull(BikolpoImeService.extractWordAtCursor("۱۲۳", ""))
        assertNull(BikolpoImeService.extractWordAtCursor("१२३", ""))

        // Sentence break isolation for Arabic/Urdu '؟' and Urdu '۔'
        assertEquals(
            Triple("", "", ""),
            BikolpoImeService.extractPreviousWordsForPrediction("كيف حالك؟ ")
        )
        assertEquals(
            Triple("", "", ""),
            BikolpoImeService.extractPreviousWordsForPrediction("یہ میرا گھر ہے۔ ")
        )
        assertEquals(
            Triple("", "मैं", "ठीक"),
            BikolpoImeService.extractPreviousWordsForPrediction("नमस्ते। मैं ठीक ")
        )
    }

    @Test
    fun englishWordSuggestionGateAndActiveWordReplacementWorkCleanly() {
        // Allowed in normal English TYPING ALPHA field when enabled
        assertTrue(
            BikolpoImeService.shouldShowEnglishSuggestions(
                wordSuggestionsEnabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT
            )
        )

        // Suppressed when disabled, non-EN, VOICE, SYMBOLS, password, URI, email, incognito, or NO_SUGGESTIONS
        assertFalse(
            BikolpoImeService.shouldShowEnglishSuggestions(
                wordSuggestionsEnabled = false,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT
            )
        )
        assertFalse(
            BikolpoImeService.shouldShowEnglishSuggestions(
                wordSuggestionsEnabled = true,
                activeLanguage = "bn",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT
            )
        )
        assertFalse(
            BikolpoImeService.shouldShowEnglishSuggestions(
                wordSuggestionsEnabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
            )
        )
        assertFalse(
            BikolpoImeService.shouldShowEnglishSuggestions(
                wordSuggestionsEnabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            )
        )
        assertFalse(
            BikolpoImeService.shouldShowEnglishSuggestions(
                wordSuggestionsEnabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                imeOptions = 0,
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            )
        )
        assertFalse(
            BikolpoImeService.shouldShowEnglishSuggestions(
                wordSuggestionsEnabled = true,
                activeLanguage = "en",
                mode = KeyboardMode.TYPING,
                symbolLayer = SymbolLayer.ALPHA,
                imeOptions = EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING,
                inputType = InputType.TYPE_CLASS_TEXT
            )
        )

        // End-of-word replacement adds trailing space when none exists
        assertEquals(
            BikolpoImeService.Companion.EnglishWordReplacementPlan(
                deleteBefore = 5,
                deleteAfter = 0,
                commitText = "tomorrow ",
                committedBefore = "See you "
            ),
            BikolpoImeService.planEnglishWordReplacement("See you tomor", "", null, "tomorrow")
        )

        // Mid-word replacement with trailing space avoids double-spacing
        assertEquals(
            BikolpoImeService.Companion.EnglishWordReplacementPlan(
                deleteBefore = 3,
                deleteAfter = 4,
                commitText = "receive",
                committedBefore = "Did you "
            ),
            BikolpoImeService.planEnglishWordReplacement("Did you rec", "ieve it", null, "receive")
        )

        // Highlighted selection replacement
        assertEquals(
            BikolpoImeService.Companion.EnglishWordReplacementPlan(
                deleteBefore = 0,
                deleteAfter = 0,
                commitText = "don't ",
                committedBefore = "I "
            ),
            BikolpoImeService.planEnglishWordReplacement("I ", "", "dont", "don't")
        )
    }
}
