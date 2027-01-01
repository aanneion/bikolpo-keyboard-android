package com.sajjadamin.bikolpo.core.prefs

enum class BikolpoScript {
    BENGALI,
    LATIN,
    ARABIC,
    DEVANAGARI
}

data class BikolpoLanguageSpec(
    val code: String,
    val englishName: String,
    val nativeName: String,
    val shortLabel: String,
    val script: BikolpoScript,
    val isRtl: Boolean,
    val digits: List<String>,
    val asciiDigits: List<String> = ASCII_DIGITS,
    val primaryPeriod: String,
    val secondaryPeriod: String,
    val commaKey: String,
    val questionKey: String,
    val longQuestionKey: String = "!"
) {
    companion object {
        val ASCII_DIGITS = listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "0")
    }
}

object BikolpoLanguageRegistry {
    val ALL: List<BikolpoLanguageSpec> = listOf(
        BikolpoLanguageSpec(
            code = "bn",
            englishName = "Bangla",
            nativeName = "বাংলা",
            shortLabel = "BN",
            script = BikolpoScript.BENGALI,
            isRtl = false,
            digits = listOf("১", "২", "৩", "৪", "৫", "৬", "৭", "৮", "৯", "০"),
            primaryPeriod = "।",
            secondaryPeriod = ".",
            commaKey = ",",
            questionKey = "?"
        ),
        BikolpoLanguageSpec(
            code = "en",
            englishName = "English",
            nativeName = "English",
            shortLabel = "EN",
            script = BikolpoScript.LATIN,
            isRtl = false,
            digits = listOf("1", "2", "3", "4", "5", "6", "7", "8", "9", "0"),
            primaryPeriod = ".",
            secondaryPeriod = "।",
            commaKey = ",",
            questionKey = "?"
        ),
        BikolpoLanguageSpec(
            code = "ar",
            englishName = "Arabic",
            nativeName = "العربية",
            shortLabel = "AR",
            script = BikolpoScript.ARABIC,
            isRtl = true,
            digits = listOf("١", "٢", "٣", "٤", "٥", "٦", "٧", "٨", "٩", "٠"),
            primaryPeriod = ".",
            secondaryPeriod = "،",
            commaKey = "،",
            questionKey = "؟"
        ),
        BikolpoLanguageSpec(
            code = "ur",
            englishName = "Urdu",
            nativeName = "اردو",
            shortLabel = "UR",
            script = BikolpoScript.ARABIC,
            isRtl = true,
            digits = listOf("۱", "۲", "۳", "۴", "۵", "۶", "۷", "۸", "۹", "۰"),
            primaryPeriod = "۔",
            secondaryPeriod = ".",
            commaKey = "،",
            questionKey = "؟"
        ),
        BikolpoLanguageSpec(
            code = "hi",
            englishName = "Hindi",
            nativeName = "हिन्दी",
            shortLabel = "HI",
            script = BikolpoScript.DEVANAGARI,
            isRtl = false,
            digits = listOf("१", "२", "३", "४", "५", "६", "७", "८", "९", "०"),
            primaryPeriod = "।",
            secondaryPeriod = ".",
            commaKey = ",",
            questionKey = "?"
        )
    )

    private val BY_CODE: Map<String, BikolpoLanguageSpec> = ALL.associateBy { it.code }
    val DEFAULT_ENABLED: List<String> = listOf("bn", "en")

    fun forCode(code: String?): BikolpoLanguageSpec {
        val normalized = code?.trim()?.lowercase()
        return BY_CODE[normalized] ?: BY_CODE.getValue("bn")
    }

    fun isSupported(code: String?): Boolean {
        val normalized = code?.trim()?.lowercase() ?: return false
        return BY_CODE.containsKey(normalized)
    }

    fun sanitizeEnabledList(rawCodes: List<String>): List<String> {
        val seen = LinkedHashSet<String>()
        for (raw in rawCodes) {
            val norm = raw.trim().lowercase()
            if (BY_CODE.containsKey(norm)) {
                seen.add(norm)
            }
        }
        return if (seen.isEmpty()) DEFAULT_ENABLED else seen.toList()
    }

    /**
     * Computes visible language slots for the adaptive top bar pill:
     * - 1 enabled language -> 1 slot
     * - 2 enabled languages -> 2 slots
     * - 3+ enabled languages -> `maxSlots` (2 or 3), always guaranteeing `activeLanguage`
     *   is visible by placing it in the last visible slot if ranked outside top `maxSlots`.
     */
    fun computeVisibleSlots(
        enabledLanguages: List<String>,
        activeLanguage: String,
        maxSlots: Int
    ): List<String> {
        val clean = sanitizeEnabledList(enabledLanguages)
        val clampedMax = maxSlots.coerceIn(1, 3)
        if (clean.size <= clampedMax) {
            return clean
        }
        val active = if (activeLanguage in clean) activeLanguage else clean.first()
        val top = clean.take(clampedMax).toMutableList()
        if (active !in top) {
            top[top.lastIndex] = active
        }
        return top
    }

    fun cycleLanguage(
        enabledLanguages: List<String>,
        activeLanguage: String,
        step: Int = 1
    ): String {
        val clean = sanitizeEnabledList(enabledLanguages)
        if (clean.size <= 1) return clean.first()
        val idx = clean.indexOf(activeLanguage)
        if (idx < 0) return clean.first()
        val nextIdx = ((idx + step) % clean.size + clean.size) % clean.size
        return clean[nextIdx]
    }
}
