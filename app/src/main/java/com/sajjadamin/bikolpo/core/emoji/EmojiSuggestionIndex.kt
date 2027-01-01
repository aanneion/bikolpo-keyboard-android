package com.sajjadamin.bikolpo.core.emoji

import java.text.Normalizer

object EmojiSuggestionIndex {

    private val KEYWORD_TO_EMOJIS: Map<String, List<String>> = buildMap {
        fun add(emojis: List<String>, vararg keys: String) {
            for (k in keys) {
                put(k, emojis)
            }
        }

        // Countries & Flags
        add(listOf("🇧🇩"), "bangladesh", "bd", "বাংলাদেশ", "বাঙালি", "বাঙ্গালী", "bangla")
        add(listOf("🇮🇳"), "india", "bharat", "ভারত", "भारत")
        add(listOf("🇵🇰"), "pakistan", "پاکستان", "পাকিস্তান")
        add(listOf("🇸🇦"), "saudi", "arabia", "makkah", "madina", "سعودي", "সৌদি")
        add(listOf("🇵🇸"), "palestine", "فلسطين", "ফিলিস্তিন")
        add(listOf("🇦🇪"), "uae", "dubai", "দুবাই")
        add(listOf("🇹🇷"), "turkey", "turkiye", "তুরস্ক")
        add(listOf("🇺🇸"), "usa", "america", "আমেরিকা")
        add(listOf("🇬🇧"), "uk", "england", "london", "লন্ডন")

        // Love & Hearts
        add(listOf("❤️", "🥰"), "love", "heart", "valobasha", "bhalobasha", "ভালোবাসা", "ভালবাসা", "হৃদয়", "প্রেম", "प्यार", "दिल")
        add(listOf("💔"), "heartbreak", "broken", "ভাঙা", "মনখারাপ")
        add(listOf("😘", "💋"), "kiss", "chumu", "চুমু")
        add(listOf("😍", "🥰"), "crush", "adore", "adorable", "সুন্দর")
        add(listOf("🤗"), "hug", "জড়িয়ে")

        // Smileys & Emotions
        add(listOf("😊", "😄"), "happy", "glad", "khushi", "khusi", "খুশি", "আনন্দ", "खुश")
        add(listOf("😂", "🤣"), "laugh", "lol", "haha", "hehe", "funny", "hasi", "হাসি", "মজা", "হাহা")
        add(listOf("😢", "😔"), "sad", "dukkho", "dukho", "kosto", "কষ্ট", "দুঃখ", "মন খারাপ")
        add(listOf("😭"), "cry", "crying", "kanna", "কান্না", "কাঁদা")
        add(listOf("😡", "😠"), "angry", "mad", "raag", "rag", "রাগ")
        add(listOf("😴", "💤"), "sleep", "sleepy", "goodnight", "ghum", "ঘুম")
        add(listOf("🤒", "🤧"), "sick", "ill", "fever", "জ্বর", "অসুস্থ")
        add(listOf("🥳", "🎉"), "party", "celebrate", "congrats", "congratulations", "অভিনন্দন", "উৎসব")
        add(listOf("😎"), "cool", "swag", "boss")
        add(listOf("🤔"), "think", "thinking", "hmm", "চিন্তা", "ভাবনা")
        add(listOf("😱", "😨"), "scared", "fear", "shocked", "ভয়")
        add(listOf("🥺"), "please", "plz", "দয়া")
        add(listOf("🤩", "✨"), "wow", "amazing", "awesome", "দারুণ", "দারুন", "অসাধারণ")
        add(listOf("😇"), "blessed", "angel")
        add(listOf("🤢", "🤮"), "vomit", "yuck")

        // Hands, Greetings & Faith
        add(listOf("🤲"), "dua", "pray", "prayer", "doya", "doa", "دعا", "دوا", "দোয়া", "দোয়া", "প্রার্থনা")
        add(listOf("🕌", "🤲"), "namaz", "salah", "salat", "mosque", "masjid", "نماز", "مسجد", "নামাজ", "মসজিদ")
        add(listOf("🌙", "✨"), "eid", "ramadan", "ramazan", "ramzan", "chand", "moon", "عید", "رمضان", "چاند", "ঈদ", "রমজান", "চাঁদ", "चाँद")
        add(listOf("🙏", "😊"), "thanks", "thank", "thankyou", "shukriya", "dhonnobad", "dhanyavaad", "شکریہ", "ধন্যবাদ", "শুকরিয়া", "শুকরিয়া", "धन्यवाद", "शुक्रिया", "नमस्ते")
        add(listOf("👍"), "ok", "okay", "thik", "good", "yes", "ha", "haan", "হ্যাঁ", "ঠিক", "ভালো", "ভাল", "अच्छा", "हाँ")
        add(listOf("👎"), "no", "dislike", "bad", "খারাপ", "না")
        add(listOf("👌"), "perfect", "nice", "চমৎকার")
        add(listOf("👏"), "clap", "bravo", "tali", "তালি", "হাততালি")
        add(listOf("👋"), "hi", "hello", "bye", "tata", "হ্যালো", "বিদায়", "টাটা")
        add(listOf("💪"), "strong", "power", "gym", "শক্তি")
        add(listOf("🤞"), "hope", "luck", "আশা")
        add(listOf("🤝"), "deal", "handshake", "friend", "dost", "বন্ধু", "दोस्त")
        add(listOf("☝️"), "one", "first")
        add(listOf("✌️"), "peace", "victory", "শান্তि", "শান্তি")
        add(listOf("💯"), "hundred", "100", "best")

        // Celebration, Food & Drink
        add(listOf("🎂", "🎉"), "birthday", "bday", "hbd", "cake", "জন্মদিন", "কেক")
        add(listOf("☕"), "coffee", "কফি", "कॉफी")
        add(listOf("🍵"), "tea", "cha", "chai", "চা", "चाय")
        add(listOf("🍕"), "pizza", "পিৎজা")
        add(listOf("🍔"), "burger", "বার্গার")
        add(listOf("🍚"), "rice", "bhat", "ভাত", "বিরিয়ানি")
        add(listOf("🍛"), "curry", "biryani", "তরকারি", "খাবার")
        add(listOf("🥭"), "mango", "aam", "আম")
        add(listOf("🍎"), "apple", "আপেল")
        add(listOf("🍌"), "banana", "কলা")
        add(listOf("🍉"), "watermelon", "তরমুজ")
        add(listOf("💧"), "water", "paani", "pani", "জল", "পানি", "पानी")
        add(listOf("🥛"), "milk", "dudh", "দুধ", "दूध")
        add(listOf("🍞"), "bread", "ruti", "রুটি", "रोटी")
        add(listOf("🐟"), "fish", "mach", "মাছ")
        add(listOf("🍗"), "chicken", "meat", "মুরগি", "মাংস")
        add(listOf("🍨", "🍦"), "icecream", "আইসক্রিম")
        add(listOf("🍫"), "chocolate", "চকলেট")
        add(listOf("🎁"), "gift", "present", "উপহার")

        // Nature & Weather
        add(listOf("🌧️", "☔"), "rain", "raining", "brishti", "bristi", "বৃষ্টি", "बारिश")
        add(listOf("☀️"), "sun", "sunny", "rod", "hot", "রোদ", "সূর্য", "গরম", "सूरज")
        add(listOf("🌸", "🌹"), "flower", "rose", "ful", "phool", "ফুল", "গোলাপ", "फूल")
        add(listOf("🌳", "🌿"), "tree", "nature", "গাছ", "প্রকৃতি")
        add(listOf("⭐", "🌟"), "star", "tara", "তারা")
        add(listOf("🔥"), "fire", "lit", "agun", "আগুন", "आग")
        add(listOf("❄️"), "cold", "snow", "winter", "শীত", "ঠান্ডা", "सर्दी")
        add(listOf("⚡"), "lightning", "fast", "বিদ্যুৎ")
        add(listOf("🌈"), "rainbow", "রংধনু")
        add(listOf("🌊"), "sea", "ocean", "wave", "সমুদ্র", "নদী")
        add(listOf("🐈", "🐱"), "cat", "biral", "বিড়াল")
        add(listOf("🐕", "🐶"), "dog", "kukur", "কুকুর")
        add(listOf("🐦"), "bird", "pakhi", "পাখি")
        add(listOf("🦋"), "butterfly", "প্রজাপতি")

        // Travel, Tech & Work
        add(listOf("🏠"), "home", "house", "basa", "basha", "bari", "বাসা", "বাড়ি", "বাড়ি", "ঘর", "घर")
        add(listOf("🏢"), "office", "work", "অফিস", "কাজ")
        add(listOf("🏫", "📚"), "school", "college", "study", "book", "বই", "স্কুল", "পড়া", "পড়া", "किताब", "स्कूल")
        add(listOf("🏥"), "hospital", "doctor", "হাসপাতাল", "ডাক্তার")
        add(listOf("📱"), "phone", "mobile", "call", "ফোন", "কল", "फोन")
        add(listOf("💻"), "laptop", "computer", "code", "coding", "ল্যাপটপ", "কম্পিউটার")
        add(listOf("📷"), "camera", "photo", "selfie", "ছবি", "ক্যামেরা")
        add(listOf("🎵", "🎶"), "music", "song", "gaan", "গান", "गाना")
        add(listOf("🚗"), "car", "gari", "গাড়ি", "গাড়ি")
        add(listOf("🚌"), "bus", "বাস")
        add(listOf("🚆"), "train", "ট্রেন")
        add(listOf("✈️"), "plane", "flight", "travel", "airport", "বিমান", "ভ্রমণ")
        add(listOf("🚲"), "bike", "bicycle", "সাইকেল")
        add(listOf("💰", "💵"), "money", "taka", "cash", "pay", "টাকা", "বেতন")
        add(listOf("⏰"), "time", "alarm", "morning", "সময়", "সময়", "সকাল", "सुबह")
        add(listOf("🌙"), "night", "rat", "রাতে", "রাত", "रात")
        add(listOf("⚽"), "football", "goal", "ফুটবল")
        add(listOf("🏏"), "cricket", "ক্রিকেট")
        add(listOf("✅"), "done", "ready", "success", "হয়েছে", "হয়েছে", "সম্পন্ন")
        add(listOf("⚠️"), "warning", "alert", "সাবধান")
        add(listOf("❓"), "question", "what", "why", "প্রশ্ন", "क्यों", "क्या")
    }

    fun suggest(vararg queries: String, maxResults: Int = 2): List<String> {
        if (queries.isEmpty() || maxResults <= 0) return emptyList()
        val results = ArrayList<String>(maxResults)
        for (raw in queries) {
            val trimmed = raw.trim()
            if (trimmed.length < 2) continue
            val normalized = if (trimmed.all { it.code < 128 }) {
                trimmed.lowercase()
            } else {
                Normalizer.normalize(trimmed, Normalizer.Form.NFC)
            }
            val matches = KEYWORD_TO_EMOJIS[normalized] ?: continue
            for (emoji in matches) {
                if (emoji !in results) {
                    results.add(emoji)
                    if (results.size >= maxResults) return results
                }
            }
        }
        return results
    }
}
