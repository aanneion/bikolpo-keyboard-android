use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::ops::Deref;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ahash::RandomState;
use edit_distance::edit_distance;
use fst::raw::Fst;
use okkhor::parser::Parser;
use upodesh::avro::Suggest;

use crate::corrector::WordCorrector;
use crate::hindi_phonetic::HindiPhoneticEngine;
use crate::phonetic_skeleton::normalize_bangla;
use crate::urdu_phonetic::UrduPhoneticEngine;

const AUTOCORRECT_JSON: &[u8] = include_bytes!("../../.tmp/riti/data/autocorrect.json");
const SUFFIX_JSON: &[u8] = include_bytes!("../../.tmp/riti/data/suffix.json");
const BANGLA_WORDS_FST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bangla_words.fst"));
const PREFS_FILENAME: &str = "bangla_typing_prefs.json";
const LEGACY_NEXT_WORD_PREFS_FILENAME: &str = "next_word_prefs.json";
const NEXT_WORD_FILE_PREFIX: &str = "next_word_";
const NEXT_WORD_FILE_SUFFIX: &str = ".json";
const MAX_SUGGESTIONS: usize = 14;
const MAX_BANGLA_PREDICTIONS: usize = 10;
const MAX_NEXT_WORD_SUGGESTIONS: usize = 6;
const MAX_NEXT_WORD_CONTEXT_KEYS: usize = 10_000;
const EVICT_TARGET_CONTEXT_KEYS: usize = 9_000;
const MAX_FOLLOWERS_PER_CONTEXT: usize = 8;
const MAX_CORRECTION_KEYS: usize = 1_500;
const EVICT_TARGET_CORRECTION_KEYS: usize = 1_300;
const MAX_CORRECTIONS_PER_WORD: usize = 6;
const SAVE_DEBOUNCE_UPDATES: u32 = 5;
const SAVE_DEBOUNCE_SECS: u64 = 3;
const PROFILE_SCHEMA_VERSION_V1: u64 = 1;
const PROFILE_SCHEMA_VERSION: u64 = 2;
const MAX_PROFILE_PAYLOAD_BYTES: usize = 20 * 1024 * 1024;
const MAX_TYPING_IMPORT_ENTRIES: usize = 8_000;
const MAX_BFS_STATES: usize = 2500;
const MAX_COLLECTED_WORDS: usize = 360;
const MAX_EXT_CHARS: usize = 12;

/// High-frequency modern Bangla words kept in sorted UTF-8 order for O(log N) prefix matching.
const COMMON_BANGLA_WORDS: &[&str] = &[
    "অনেক",
    "অফিস",
    "অবশ্যই",
    "অবস্থা",
    "অর্থ",
    "আইন",
    "আগামী",
    "আগামীকাল",
    "আচ্ছা",
    "আছি",
    "আছে",
    "আছেন",
    "আজ",
    "আজকে",
    "আপনার",
    "আপনি",
    "আবার",
    "আমরা",
    "আমাদের",
    "আমার",
    "আমি",
    "আরও",
    "আশা",
    "আসছি",
    "আসছে",
    "আসতে",
    "আসা",
    "আসুন",
    "ইংরেজি",
    "ইউনিভার্সিটি",
    "ইতিহাস",
    "ইন্টারনেট",
    "উত্তর",
    "উন্নয়ন",
    "উপজেলা",
    "উপায়",
    "এই",
    "একটা",
    "একটু",
    "একসাথে",
    "এখন",
    "এখানে",
    "এটা",
    "এবং",
    "এমন",
    "এরকম",
    "এলাকা",
    "ওখানে",
    "ওটা",
    "কখন",
    "কখনো",
    "কত",
    "কথা",
    "কম",
    "কম্পিউটার",
    "করছি",
    "করছে",
    "করছেন",
    "করতে",
    "করব",
    "করবে",
    "করবেন",
    "করা",
    "করুন",
    "করে",
    "করেছি",
    "করেছে",
    "কলকাতা",
    "কলম",
    "কলেজ",
    "কাছে",
    "কাজ",
    "কারণ",
    "কাল",
    "কালকে",
    "কিছু",
    "কিন্তু",
    "কিবোর্ড",
    "কীভাবে",
    "কেন",
    "কেমন",
    "কোথায়",
    "কোন",
    "কোনো",
    "কয়টা",
    "খবর",
    "খাওয়া",
    "খারাপ",
    "খুব",
    "খুশি",
    "খেলা",
    "গতকাল",
    "গল্প",
    "গান",
    "গাড়ি",
    "গিয়ে",
    "গ্রাম",
    "ঘণ্টা",
    "ঘর",
    "চলছে",
    "চলো",
    "চাই",
    "চাওয়া",
    "চাকরি",
    "চার",
    "চিন্তা",
    "ছবি",
    "ছাত্র",
    "ছোট",
    "জন্য",
    "জানতে",
    "জানাবেন",
    "জানি",
    "জায়গা",
    "জীবন",
    "টাকা",
    "ঠিক",
    "ডাক্তার",
    "ঢাকা",
    "তখন",
    "তবে",
    "তাদের",
    "তাহলে",
    "তিন",
    "তিনি",
    "তুমি",
    "তোমাদের",
    "তোমার",
    "থাকবে",
    "থাকা",
    "থাকি",
    "থাকে",
    "থেকে",
    "দরকার",
    "দাম",
    "দিন",
    "দিয়ে",
    "দুই",
    "দুপুর",
    "দেওয়া",
    "দেখছি",
    "দেখতে",
    "দেখা",
    "দেশ",
    "ধন্যবাদ",
    "নতুন",
    "নদী",
    "নম্বর",
    "না",
    "নাকি",
    "নাম",
    "নিয়ে",
    "নেই",
    "নেওয়া",
    "পছন্দ",
    "পথ",
    "পর",
    "পরা",
    "পরাগ",
    "পরামর্শ",
    "পরিবার",
    "পরীক্ষা",
    "পরে",
    "পানি",
    "পারছি",
    "পারব",
    "পারি",
    "পারে",
    "পারেন",
    "পাশে",
    "পুলিশ",
    "পৃথিবী",
    "প্রথম",
    "প্রশ্ন",
    "প্রয়োজন",
    "পড়ছি",
    "পড়তে",
    "পড়া",
    "পড়ালেখা",
    "পড়াশোনা",
    "ফেসবুক",
    "ফোন",
    "বই",
    "বছর",
    "বন্ধু",
    "বলছি",
    "বলতে",
    "বলা",
    "বলে",
    "বলেন",
    "বাংলা",
    "বাংলাদেশ",
    "বাংলাদেশি",
    "বাংলাদেশী",
    "বাংলায়",
    "বাইরে",
    "বাজার",
    "বাবা",
    "বাড়ি",
    "বিকল্প",
    "বিকাল",
    "বিকাশ",
    "বিকেল",
    "বিক্রি",
    "বিক্রয়",
    "বিজ্ঞান",
    "বিদ্যালয়",
    "বিশ্ববিদ্যালয়",
    "বিষয়",
    "বৃষ্টি",
    "বেশি",
    "বোন",
    "ব্যবহার",
    "বড়",
    "ভাই",
    "ভাত",
    "ভালো",
    "ভালোবাসা",
    "ভাষা",
    "মনে",
    "মসজিদ",
    "মা",
    "মাথা",
    "মানুষ",
    "মাস",
    "মিষ্টি",
    "মুখ",
    "মেয়ে",
    "মোবাইল",
    "যখন",
    "যদি",
    "যাওয়া",
    "যাচ্ছি",
    "যাবে",
    "যায়",
    "যেতে",
    "যেন",
    "রকম",
    "রাত",
    "রাস্তা",
    "লিখছি",
    "লিখতে",
    "লেখা",
    "লোক",
    "শহর",
    "শিক্ষক",
    "শুরু",
    "শেষ",
    "শোনা",
    "সকাল",
    "সত্যি",
    "সন্ধ্যা",
    "সব",
    "সবকিছু",
    "সবসময়",
    "সবাই",
    "সমস্যা",
    "সময়",
    "সহজ",
    "সাথে",
    "সুন্দর",
    "সুস্থ",
    "স্কুল",
    "স্বাগতম",
    "হওয়া",
    "হচ্ছে",
    "হবে",
    "হাত",
    "হাসপাতাল",
    "হ্যাঁ",
    "হয়",
    "হয়েছে",
];

pub struct BanglaTypingEngine {
    phonetic: Parser,
    dict: Suggest,
    words_fst: Fst<&'static [u8]>,
    suffix: HashMap<String, String, RandomState>,
    autocorrect: HashMap<String, String, RandomState>,
    selections: HashMap<String, String, RandomState>,
    prefix_counts: HashMap<String, u32, RandomState>,
    corrections: HashMap<String, Vec<NextWordEntry>, RandomState>,
    next_word: NextWordPredictor,
    corrector: WordCorrector,
    hindi_phonetic: HindiPhoneticEngine,
    urdu_phonetic: UrduPhoneticEngine,
    cache: HashMap<String, Vec<RankedWord>, RandomState>,
    pbuffer: String,
    prefs_path: Option<PathBuf>,
}

impl Drop for BanglaTypingEngine {
    fn drop(&mut self) {
        self.next_word.flush_if_dirty();
    }
}

#[derive(Clone, Debug, Eq)]
enum RankedWord {
    Pinned(String),
    AutoCorrect(String),
    Dict(String, u16),
    Phonetic(String),
}

impl RankedWord {
    fn as_str(&self) -> &str {
        match self {
            Self::Pinned(s) | Self::AutoCorrect(s) | Self::Dict(s, _) | Self::Phonetic(s) => s,
        }
    }

    fn into_string(self) -> String {
        match self {
            Self::Pinned(s) | Self::AutoCorrect(s) | Self::Dict(s, _) | Self::Phonetic(s) => s,
        }
    }

    fn with_text(&self, text: String) -> Self {
        match self {
            Self::Pinned(_) => Self::Pinned(text),
            Self::AutoCorrect(_) => Self::AutoCorrect(text),
            Self::Dict(_, score) => Self::Dict(text, *score),
            Self::Phonetic(_) => Self::Phonetic(text),
        }
    }

    fn rank_tuple(&self) -> (u8, u16) {
        match self {
            Self::Pinned(_) => (0, 0),
            Self::AutoCorrect(_) => (1, 0),
            Self::Dict(_, dist) => (2, *dist),
            Self::Phonetic(_) => (3, 0),
        }
    }
}

impl PartialEq for RankedWord {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Ord for RankedWord {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank_tuple().cmp(&other.rank_tuple())
    }
}

impl PartialOrd for RankedWord {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl BanglaTypingEngine {
    pub fn new(data_dir: &str) -> Self {
        let suffix: HashMap<String, String, RandomState> =
            serde_json::from_slice(SUFFIX_JSON).unwrap_or_else(|_| HashMap::with_hasher(RandomState::new()));
        let mut autocorrect: HashMap<String, String, RandomState> =
            serde_json::from_slice(AUTOCORRECT_JSON).unwrap_or_else(|_| HashMap::with_hasher(RandomState::new()));
        autocorrect
            .entry("facebook".to_string())
            .and_modify(|v| {
                if v == "feisbuk" {
                    *v = "fesbuk".to_string();
                }
            })
            .or_insert_with(|| "fesbuk".to_string());

        let (prefs_path, next_word_data_dir) = if data_dir.trim().is_empty() {
            (None, None)
        } else {
            let dir = PathBuf::from(data_dir);
            if dir.is_dir() {
                (Some(dir.join(PREFS_FILENAME)), Some(dir))
            } else {
                (None, None)
            }
        };

        let (selections, prefix_counts, corrections) = load_prefs(prefs_path.as_deref());
        let words_fst = Fst::new(BANGLA_WORDS_FST).expect("valid embedded bangla_words.fst");
        let next_word = NextWordPredictor::new(next_word_data_dir.clone());
        let corrector = WordCorrector::new();
        let hindi_phonetic = HindiPhoneticEngine::new(next_word_data_dir.as_deref());
        let urdu_phonetic = UrduPhoneticEngine::new(next_word_data_dir.as_deref());

        Self {
            phonetic: Parser::new_phonetic(),
            dict: Suggest::new(),
            words_fst,
            suffix,
            autocorrect,
            selections,
            prefix_counts,
            corrections,
            next_word,
            corrector,
            hindi_phonetic,
            urdu_phonetic,
            cache: HashMap::with_capacity_and_hasher(64, RandomState::new()),
            pbuffer: String::with_capacity(64),
            prefs_path,
        }
    }

    pub fn suggest(&mut self, ascii_input: &str) -> Vec<String> {
        if ascii_input.is_empty() {
            return Vec::new();
        }

        let mut splitted = SplittedString::split(ascii_input, false);
        let preceding_bn = self.phonetic.convert(splitted.preceding());
        let trailing_bn = self.phonetic.convert(splitted.trailing());
        splitted.map(preceding_bn, trailing_bn);

        if splitted.word().is_empty() {
            return vec![format!("{}{}", splitted.preceding(), splitted.trailing())];
        }

        let word = splitted.word();
        let candidates = self.compute_direct_candidates(word);
        let mut direct_words: Vec<String> = Vec::with_capacity(candidates.len().min(MAX_SUGGESTIONS));
        for c in candidates.into_iter().take(MAX_SUGGESTIONS) {
            let w = normalize_bangla(c.as_str());
            if !direct_words.contains(&w) {
                direct_words.push(w);
            }
        }

        let mut combined = direct_words.clone();
        if word.len() >= 2 && splitted.trailing().is_empty() && !direct_words.is_empty() {
            let per_base: Vec<Vec<String>> = direct_words
                .iter()
                .take(3)
                .map(|base| self.predict_bangla(base))
                .collect();
            let mut round = 0;
            'outer: while combined.len() < MAX_SUGGESTIONS {
                let mut added_any = false;
                for list in &per_base {
                    if let Some(comp) = list.get(round) {
                        if !combined.contains(comp) {
                            combined.push(comp.clone());
                            if combined.len() >= MAX_SUGGESTIONS {
                                break 'outer;
                            }
                        }
                        added_any = true;
                    }
                }
                if !added_any {
                    break;
                }
                round += 1;
            }
        }

        let has_meta = !splitted.preceding().is_empty() || !splitted.trailing().is_empty();
        if !has_meta {
            return combined;
        }
        combined
            .into_iter()
            .map(|w| format!("{}{}{}", splitted.preceding(), w, splitted.trailing()))
            .collect()
    }

    pub fn suggest_json(&mut self, ascii_input: &str) -> String {
        string_vec_to_json(&self.suggest(ascii_input))
    }

    pub fn predict_bangla(&self, bangla_prefix: &str) -> Vec<String> {
        let trimmed = bangla_prefix.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let clean_prefix = normalize_bangla(trimmed);
        let prefix_chars = clean_prefix.chars().count();
        let Some(encoded_prefix) = encode_bangla_prefix(&clean_prefix) else {
            return Vec::new();
        };

        let mut pool: HashSet<String> = HashSet::with_capacity(64);

        // 1. Always consider learned selections matching prefix.
        for word in self.prefix_counts.keys() {
            if word.starts_with(&clean_prefix) && word.chars().count() > prefix_chars {
                pool.insert(word.clone());
            }
        }

        // 2. O(log N) scan of high-frequency modern words matching prefix.
        let start_idx = COMMON_BANGLA_WORDS.partition_point(|w| *w < clean_prefix.as_str());
        for &common_word in &COMMON_BANGLA_WORDS[start_idx..] {
            if !common_word.starts_with(&clean_prefix) {
                break;
            }
            if common_word.chars().count() > prefix_chars {
                pool.insert(common_word.to_string());
            }
        }

        // 3. Breadth-first FST subtree traversal under encoded_prefix.
        if let Some(root_addr) = self.find_fst_prefix_addr(&encoded_prefix) {
            let mut queue: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
            queue.push_back((root_addr, Vec::new()));
            let mut visited = 0usize;

            while let Some((addr, suffix)) = queue.pop_front() {
                if visited >= MAX_BFS_STATES || pool.len() >= MAX_COLLECTED_WORDS {
                    break;
                }
                visited += 1;

                let node = self.words_fst.node(addr);
                if !suffix.is_empty()
                    && node.is_final()
                    && let Some(decoded_suffix) = decode_bangla_bytes(&suffix)
                {
                    let mut full = String::with_capacity(clean_prefix.len() + decoded_suffix.len());
                    full.push_str(&clean_prefix);
                    full.push_str(&decoded_suffix);
                    pool.insert(full);
                }

                if suffix.len() >= MAX_EXT_CHARS {
                    continue;
                }

                for trans in node.transitions() {
                    let mut next_suffix = Vec::with_capacity(suffix.len() + 1);
                    next_suffix.extend_from_slice(&suffix);
                    next_suffix.push(trans.inp);
                    queue.push_back((trans.addr, next_suffix));
                }
            }
        }

        let mut scored: Vec<(u32, u8, u16, usize, String)> = pool
            .into_iter()
            .map(|w| {
                let learned_count = self.prefix_counts.get(&w).copied().unwrap_or(0);
                let is_common = u8::from(!is_common_bangla_word(&w));
                let penalty = morphological_penalty(&w);
                let char_len = w.chars().count();
                (learned_count, is_common, penalty, char_len, w)
            })
            .collect();

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
                .then_with(|| a.4.cmp(&b.4))
        });

        scored
            .into_iter()
            .take(MAX_BANGLA_PREDICTIONS)
            .map(|(_, _, _, _, word)| word)
            .collect()
    }

    pub fn predict_bangla_json(&self, bangla_prefix: &str) -> String {
        string_vec_to_json(&self.predict_bangla(bangla_prefix))
    }

    pub fn suggest_hindi(&self, ascii_input: &str) -> Vec<String> {
        self.hindi_phonetic.suggest(ascii_input)
    }

    pub fn suggest_hindi_json(&self, ascii_input: &str) -> String {
        string_vec_to_json(&self.suggest_hindi(ascii_input))
    }

    pub fn learn_hindi(&mut self, ascii_input: &str, chosen_word: &str) {
        self.hindi_phonetic.learn(ascii_input, chosen_word);
    }

    pub fn suggest_urdu(&self, ascii_input: &str) -> Vec<String> {
        self.urdu_phonetic.suggest(ascii_input)
    }

    pub fn suggest_urdu_json(&self, ascii_input: &str) -> String {
        string_vec_to_json(&self.suggest_urdu(ascii_input))
    }

    pub fn learn_urdu(&mut self, ascii_input: &str, chosen_word: &str) {
        self.urdu_phonetic.learn(ascii_input, chosen_word);
    }

    pub fn suggest_english(&mut self, current_word: &str, prev_words_json: &str) -> Vec<String> {
        let (prev3, prev2, prev1) = parse_prev_words_json(prev_words_json);
        let trimmed = current_word.trim();
        if trimmed.is_empty() || !trimmed.chars().any(|c| c.is_ascii_alphabetic()) {
            let mut next = self.next_word.predict(&prev3, &prev2, &prev1, "en");
            next.truncate(5);
            return next;
        }
        let context_scores = self.next_word.context_scores(&prev3, &prev2, &prev1, "en");
        let learned_en_vocab = self.next_word.vocab_words("en");
        self.corrector
            .suggest_english(trimmed, &context_scores, &learned_en_vocab)
    }

    pub fn suggest_english_json(&mut self, current_word: &str, prev_words_json: &str) -> String {
        string_vec_to_json(&self.suggest_english(current_word, prev_words_json))
    }

    pub fn predict_next(&mut self, prev3: &str, prev2: &str, prev1: &str, language: &str) -> Vec<String> {
        self.next_word.predict(prev3, prev2, prev1, language)
    }

    pub fn predict_next_json(&mut self, prev3: &str, prev2: &str, prev1: &str, language: &str) -> String {
        string_vec_to_json(&self.predict_next(prev3, prev2, prev1, language))
    }

    pub fn learn_sequence(
        &mut self,
        prev3: &str,
        prev2: &str,
        prev1: &str,
        next_word: &str,
        language: &str,
    ) {
        self.next_word.learn(prev3, prev2, prev1, next_word, language);
    }

    pub fn correct_word(
        &mut self,
        word: &str,
        prev3: &str,
        prev2: &str,
        prev1: &str,
        language: &str,
    ) -> Vec<String> {
        let trimmed = word.trim();
        let norm_key = normalize_correction_key(trimmed);
        let learned_corrections = self.corrections.get(&norm_key);
        let ctx_lang = if trimmed.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c)) {
            "bn".to_string()
        } else if trimmed.chars().any(|c| c.is_ascii_alphabetic()) {
            "en".to_string()
        } else {
            normalize_lang_code(language)
        };
        let context_scores = self.next_word.context_scores(prev3, prev2, prev1, &ctx_lang);

        let mut learned_bn_vocab: Vec<String> = Vec::new();
        let mut learned_en_vocab: Vec<String> = Vec::new();
        let mut learned_script_vocab: Vec<String> = Vec::new();
        if ctx_lang == "bn" {
            learned_bn_vocab = self.next_word.vocab_words("bn");
            for w in self.prefix_counts.keys().take(200) {
                learned_bn_vocab.push(w.clone());
            }
        } else if ctx_lang == "en" {
            learned_en_vocab = self.next_word.vocab_words("en");
        } else {
            learned_script_vocab = self.next_word.vocab_words(&ctx_lang);
        }

        self.corrector.correct_word(
            trimmed,
            &self.words_fst,
            learned_corrections,
            &context_scores,
            &learned_bn_vocab,
            &learned_en_vocab,
            &learned_script_vocab,
        )
    }

    pub fn correct_word_json(
        &mut self,
        word: &str,
        prev3: &str,
        prev2: &str,
        prev1: &str,
        language: &str,
    ) -> String {
        string_vec_to_json(&self.correct_word(word, prev3, prev2, prev1, language))
    }

    pub fn learn_correction(
        &mut self,
        original_word: &str,
        chosen_word: &str,
        prev3: &str,
        prev2: &str,
        prev1: &str,
        language: &str,
    ) {
        let key = normalize_correction_key(original_word);
        let val = normalize_correction_val(chosen_word);
        if key.is_empty() || val.is_empty() || key == normalize_correction_key(&val) {
            return;
        }
        let seq_lang = if chosen_word.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c)) {
            "bn".to_string()
        } else if chosen_word.is_ascii() {
            "en".to_string()
        } else {
            normalize_lang_code(language)
        };
        let seq = self.next_word.allocate_seq(&seq_lang);
        upsert_correction_entry(&mut self.corrections, key, &val, seq, 1);
        if self.corrections.len() > MAX_CORRECTION_KEYS {
            evict_oldest_corrections(&mut self.corrections);
        }
        self.save_prefs();

        if !prev1.trim().is_empty() {
            self.next_word.learn(prev3, prev2, prev1, &val, &seq_lang);
        }
    }

    pub fn flush(&mut self) {
        self.next_word.flush_if_dirty();
    }

    pub fn export_profile(&mut self) -> String {
        self.flush();
        let exported_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let encoded_corrections = encode_corrections_json(&self.corrections);
        let hindi_selections = self.hindi_phonetic.export_selections();
        let urdu_selections = self.urdu_phonetic.export_selections();
        let by_language = self.next_word.export_all_languages();
        let payload = serde_json::json!({
            "schema_version": PROFILE_SCHEMA_VERSION,
            "exported_at": exported_at,
            "typing_preferences": {
                "selections": self.selections,
                "prefix_counts": self.prefix_counts,
                "corrections": encoded_corrections,
                "hindi_selections": hindi_selections,
            },
            "urdu_typing_preferences": urdu_selections,
            "next_word_by_language": by_language,
        });
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn import_profile(&mut self, payload: &str, merge: bool) -> Result<ImportStats, String> {
        if payload.len() > MAX_PROFILE_PAYLOAD_BYTES {
            return Err("Backup file is too large".to_string());
        }
        if payload.trim().is_empty() {
            return Err("Backup file is empty".to_string());
        }
        let root: serde_json::Value =
            serde_json::from_str(payload).map_err(|_| "Invalid backup file format".to_string())?;
        let Some(root_obj) = root.as_object() else {
            return Err("Invalid backup file format".to_string());
        };
        let schema_version = root_obj.get("schema_version").and_then(|v| v.as_u64());
        if schema_version != Some(PROFILE_SCHEMA_VERSION)
            && schema_version != Some(PROFILE_SCHEMA_VERSION_V1)
        {
            return Err("Unsupported backup version".to_string());
        }

        let typing_val = root_obj.get("typing_preferences");
        let has_typing = typing_val.is_some_and(|v| v.is_object());
        let has_next_word = root_obj.get("next_word_by_language").is_some_and(|v| v.is_object())
            || root_obj.get("next_word_preferences").is_some_and(|v| v.is_object());
        if !has_typing || !has_next_word {
            return Err("Backup file is missing required sections".to_string());
        }

        let (parsed_selections, parsed_prefix_counts, parsed_corrections) =
            parse_typing_prefs_value(typing_val.unwrap())?;

        if merge {
            for (k, v) in parsed_selections {
                self.selections.entry(k).or_insert(v);
            }
            for (k, cnt) in parsed_prefix_counts {
                let entry = self.prefix_counts.entry(k).or_insert(0);
                *entry = entry.saturating_add(cnt);
            }
            for (k, entries) in parsed_corrections {
                for e in entries {
                    upsert_correction_entry(&mut self.corrections, k.clone(), &e.word, e.last_seq, e.count);
                }
            }
            if self.corrections.len() > MAX_CORRECTION_KEYS {
                evict_oldest_corrections(&mut self.corrections);
            }
        } else {
            self.selections = parsed_selections;
            self.prefix_counts = parsed_prefix_counts;
            self.corrections = parsed_corrections;
        }

        let typing_val_obj = typing_val.and_then(|v| v.as_object());
        let hindi_sel_val = typing_val_obj.and_then(|o| o.get("hindi_selections"));
        let hindi_count = self.hindi_phonetic.import_selections(hindi_sel_val, merge)?;

        let urdu_sel_val = root_obj
            .get("urdu_typing_preferences")
            .or_else(|| typing_val_obj.and_then(|o| o.get("urdu_typing_preferences")));
        let urdu_count = self.urdu_phonetic.import_selections(urdu_sel_val, merge)?;

        let next_word_contexts_count = self.next_word.import_profile_section(root_obj, merge)?;
        self.cache.clear();
        self.save_prefs();

        Ok(ImportStats {
            typing_prefs_count: self.selections.len()
                + self.prefix_counts.len()
                + self.corrections.len()
                + hindi_count
                + urdu_count,
            next_word_contexts_count,
        })
    }

    pub fn reload_from_disk(&mut self) {
        self.cache.clear();
        let (selections, prefix_counts, corrections) = load_prefs(self.prefs_path.as_deref());
        self.selections = selections;
        self.prefix_counts = prefix_counts;
        self.corrections = corrections;
        self.hindi_phonetic.reload_from_disk();
        self.urdu_phonetic.reload_from_disk();
        self.next_word.reload_from_disk();
    }

    pub fn clear_learned(&mut self) {
        self.selections.clear();
        self.prefix_counts.clear();
        self.corrections.clear();
        self.cache.clear();
        if let Some(path) = &self.prefs_path {
            let _ = std::fs::remove_file(path);
            let _ = std::fs::remove_file(path.with_extension("json.tmp"));
        }
        self.hindi_phonetic.clear_learned();
        self.urdu_phonetic.clear_learned();
        self.next_word.clear_learned();
    }

    pub fn learn(&mut self, ascii_input: &str, chosen_word: &str) {
        let clean_input = SplittedString::split(ascii_input, false).word().to_string();
        let clean_chosen_raw = SplittedString::split(chosen_word, true).word().to_string();
        let clean_chosen = normalize_bangla(&clean_chosen_raw);
        if clean_chosen.is_empty() {
            return;
        }

        let is_ascii_phonetic_input = !clean_input.is_empty() && clean_input.is_ascii();
        if is_ascii_phonetic_input {
            let direct = self.compute_direct_candidates(&clean_input);
            let is_direct_candidate = direct
                .iter()
                .any(|c| normalize_bangla(c.as_str()) == clean_chosen);

            if is_direct_candidate {
                let already_same = self
                    .selections
                    .get(&clean_input)
                    .is_some_and(|existing| existing == &clean_chosen);
                if already_same {
                    return;
                }
                self.selections.insert(clean_input, clean_chosen);
                self.save_prefs();
                return;
            }
        }

        // Prefix completions (in either Phonetic or কখগ mode) only boost completion frequency;
        // they never overwrite exact phonetic candidate #1 for `clean_input`.
        let entry = self.prefix_counts.entry(clean_chosen).or_insert(0);
        *entry = entry.saturating_add(1);
        self.save_prefs();
    }

    fn compute_direct_candidates(&mut self, word: &str) -> Vec<RankedWord> {
        self.pbuffer.clear();
        self.phonetic.convert_into(word, &mut self.pbuffer);
        let phonetic_base = self.pbuffer.clone();

        self.ensure_base_cached(word);

        let mut candidates = self.build_suffixed_candidates(word);
        if word.contains("ksh") {
            let alt_word = word.replace("ksh", "kSh");
            self.ensure_base_cached(&alt_word);
            for item in self.build_suffixed_candidates(&alt_word) {
                push_unique(&mut candidates, item);
            }
            let alt_bn = self.phonetic.convert(&alt_word);
            if !alt_bn.is_empty() {
                push_unique(&mut candidates, RankedWord::Dict(alt_bn, 5));
            }
        }
        if !phonetic_base.is_empty() {
            push_unique(&mut candidates, RankedWord::Phonetic(phonetic_base));
        }

        // Prioritize previously learned user choice (exact word or base+suffix).
        if let Some(preferred) = self.resolve_preferred_word(word) {
            if let Some(pos) = candidates.iter().position(|c| c.as_str() == preferred) {
                let chosen = candidates.remove(pos);
                candidates.insert(0, RankedWord::Pinned(chosen.into_string()));
            } else {
                candidates.insert(0, RankedWord::Pinned(preferred));
            }
        }

        // Sort non-pinned candidates by rank.
        let sort_start = usize::from(matches!(candidates.first(), Some(RankedWord::Pinned(_))));
        candidates[sort_start..].sort();
        candidates
    }

    fn find_fst_prefix_addr(&self, encoded_prefix: &[u8]) -> Option<usize> {
        let mut node = self.words_fst.root();
        for &b in encoded_prefix {
            let trans_idx = node.find_input(b)?;
            let addr = node.transition_addr(trans_idx);
            node = self.words_fst.node(addr);
        }
        Some(node.addr())
    }

    fn save_prefs(&self) {
        let Some(path) = &self.prefs_path else {
            return;
        };
        let encoded_corrections = encode_corrections_json(&self.corrections);
        let payload = serde_json::json!({
            "selections": self.selections,
            "prefix_counts": self.prefix_counts,
            "corrections": encoded_corrections,
        });
        if let Ok(serialized) = serde_json::to_vec(&payload) {
            let tmp_path = path.with_extension("json.tmp");
            if std::fs::write(&tmp_path, serialized).is_ok() {
                let _ = std::fs::rename(&tmp_path, path);
            }
        }
    }

    fn ensure_base_cached(&mut self, word: &str) {
        if word.is_empty() || self.cache.contains_key(word) {
            return;
        }
        let phonetic_for_word = self.phonetic.convert(word);
        let mut base_list: Vec<RankedWord> = Vec::with_capacity(16);
        if let Some(corrected_ascii) = self.autocorrect.get(word) {
            let corrected_bn = self.phonetic.convert(corrected_ascii);
            if !corrected_bn.is_empty() {
                push_unique(&mut base_list, RankedWord::AutoCorrect(corrected_bn));
            }
        }

        let mut dict_items = self.dict.suggest(word);
        dict_items.sort();
        for item in dict_items {
            let dist = edit_distance(&phonetic_for_word, &item).min(u16::MAX as usize / 10) as u16;
            push_unique(&mut base_list, RankedWord::Dict(item, dist * 10));
        }

        if self.cache.len() > 512 {
            self.cache.clear();
        }
        self.cache.insert(word.to_string(), base_list);
    }

    fn build_suffixed_candidates(&mut self, word: &str) -> Vec<RankedWord> {
        let mut list = self.cache.get(word).cloned().unwrap_or_default();
        if word.len() <= 2 {
            return list;
        }

        for (idx, _) in word.char_indices().skip(1) {
            let suffix_key = &word[idx..];
            let Some(suffix) = self.suffix.get(suffix_key).cloned() else {
                continue;
            };
            let base_key = &word[..idx];
            self.ensure_base_cached(base_key);
            let Some(base_entries) = self.cache.get(base_key) else {
                continue;
            };
            for base in base_entries {
                let combined = join_base_and_suffix(base.as_str(), &suffix);
                push_unique(&mut list, base.with_text(combined));
            }
        }
        list
    }

    fn resolve_preferred_word(&self, word: &str) -> Option<String> {
        if let Some(direct) = self.selections.get(word) {
            return Some(direct.clone());
        }
        if word.len() < 2 {
            return None;
        }
        for (idx, _) in word.char_indices().skip(1) {
            let suffix_key = &word[idx..];
            if let Some(suffix) = self.suffix.get(suffix_key) {
                let base_key = &word[..idx];
                if let Some(base_word) = self.selections.get(base_key) {
                    return Some(join_base_and_suffix(base_word, suffix));
                }
            }
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportStats {
    pub typing_prefs_count: usize,
    pub next_word_contexts_count: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct NextWordEntry {
    pub(crate) word: String,
    pub(crate) count: u32,
    pub(crate) last_seq: u64,
}

/// Curated everyday Bangla conversational bigrams (normalized precomposed forms).
const BN_BIGRAM_SEEDS: &[(&str, &[&str])] = &[
    ("আমি", &["এখন", "ভালো", "ভাত", "আজ", "একটা", "কাল"]),
    ("আমরা", &["সবাই", "এখন", "একসাথে", "আজ", "কাল"]),
    ("আমার", &["মনে", "কাছে", "বাসায়", "ফোন", "নাম"]),
    ("আমাদের", &["দেশে", "সবাই", "কাজ", "সাথে", "সময়"]),
    ("আপনি", &["কেমন", "কোথায়", "কি", "কখন", "এখন"]),
    ("আপনার", &["নাম", "সাথে", "খবর", "কাজ", "বাসা"]),
    ("তুমি", &["কেমন", "কোথায়", "কি", "কখন", "এখন"]),
    ("তোমার", &["খবর", "সাথে", "বাসায়", "ফোন", "নাম"]),
    ("কেমন", &["আছেন", "আছো", "লাগছে", "হলো", "আছে"]),
    ("ভালো", &["আছি", "লাগছে", "হবে", "কাজ", "থাকো"]),
    ("ধন্যবাদ", &["ভাই", "আপনাকে", "অনেক", "সবাইকে"]),
    ("কি", &["করছেন", "খবর", "অবস্থা", "হলো", "করছো"]),
    ("কী", &["করছেন", "খবর", "অবস্থা", "হলো", "ভাবে"]),
    ("আজকে", &["কি", "অনেক", "খুব", "সকালে", "রাতে"]),
    ("আজ", &["সকালে", "বিকেলে", "রাতে", "অনেক", "একটা"]),
    ("কাল", &["সকালে", "বিকেলে", "রাতে", "যাবো", "দেখা"]),
    ("কালকে", &["সকালে", "দেখা", "কাজ", "কি"]),
    ("ভাই", &["কেমন", "একটু", "একটা", "কোথায়", "ভালো"]),
    ("আপু", &["কেমন", "একটু", "ভালো", "কোথায়"]),
    ("আসসালামু", &["আলাইকুম"]),
    ("ওয়ালাইকুম", &["আসসালাম"]),
    ("ইনশাআল্লাহ", &["হবে", "সব", "ভালো", "কাল"]),
    ("অনেক", &["সুন্দর", "ভালো", "ধন্যবাদ", "সময়", "দিন"]),
    ("খুব", &["ভালো", "সুন্দর", "শীঘ্রই", "খুশি", "জরুরি"]),
    ("এখন", &["কি", "আমি", "কোথায়", "একটু", "বাসায়"]),
    ("কোথায়", &["যাচ্ছেন", "যাচ্ছো", "আছেন", "আছো", "থাকো"]),
    ("কখন", &["আসবেন", "যাবেন", "শুরু", "হবে", "ফিরবেন"]),
    ("কেন", &["এমন", "হলো", "জানি", "বললেন", "করলে"]),
    ("সবাই", &["কেমন", "ভালো", "মিলে", "একসাথে"]),
    ("সব", &["ভালো", "ঠিক", "সময়", "কিছু"]),
    ("একটু", &["পরে", "সময়", "অপেক্ষা", "আগে", "দেখুন"]),
    ("একটা", &["কথা", "কাজ", "ছবি", "সময়", "জিনিস"]),
    ("কোন", &["সময়", "জায়গায়", "সমস্যা", "কাজে"]),
    ("বাংলা", &["ভাষা", "দেশ", "কিবোর্ড", "লিখছি", "ভালোবাসি"]),
    ("বাংলাদেশ", &["আমার", "অনেক", "সুন্দর", "একটা"]),
    ("সময়", &["হলে", "মতো", "লাগবে", "নেই", "পাই"]),
    ("কাজ", &["করছি", "করতে", "চলছে", "শেষ", "আছে"]),
    ("কথা", &["বলছি", "বলে", "হবে", "ছিল", "শুনুন"]),
    ("দেখা", &["হবে", "করব", "যায়", "হচ্ছে"]),
    ("টাকা", &["লাগবে", "পাঠিয়েছি", "দিয়েছি", "আছে"]),
    ("ফোন", &["করব", "করো", "করবেন", "ধরো", "করেছিলাম"]),
    ("বাসায়", &["আছি", "যাচ্ছি", "আসবেন", "ফিরছি"]),
    ("অফিসে", &["আছি", "যাচ্ছি", "কাজ", "থাকব"]),
    ("সকাল", &["থেকে", "বেলা", "হয়ে", "নাশতা"]),
    ("রাতে", &["কথা", "দেখা", "খাবার", "ঘুম"]),
    ("হ্যাঁ", &["আমি", "ঠিক", "অবশ্যই", "ভাই"]),
    ("না", &["ভাই", "আমি", "থাক", "এখন"]),
    ("যদি", &["সময়", "কোনো", "আপনি", "তুমি"]),
    ("তাহলে", &["আমি", "আমরা", "কখন", "ভালো"]),
    ("কারণ", &["আমি", "এটা", "সময়", "আজ"]),
    ("কিন্তু", &["এখন", "আমি", "এটা", "তবুও"]),
];

const BN_TRIGRAM_SEEDS: &[((&str, &str), &[&str])] = &[
    (("আমি", "ভালো"), &["আছি", "হয়ে", "লাগছে"]),
    (("আমি", "এখন"), &["বাসায়", "অফিসে", "বের", "ব্যস্ত"]),
    (("আপনি", "কেমন"), &["আছেন", "বোধ"]),
    (("তুমি", "কেমন"), &["আছো", "আছ"]),
    (("অনেক", "ভালো"), &["লেগেছে", "হয়েছে", "আছি", "মানুষ"]),
    (("খুব", "ভালো"), &["আছি", "লেগেছে", "হয়েছে", "কাজ"]),
    (("ধন্যবাদ", "ভাই"), &["অনেক", "ভালো"]),
    (("সব", "ঠিক"), &["আছে", "হয়ে", "ঠাক"]),
    (("কি", "খবর"), &["ভাই", "আপনার", "তোমার", "সব"]),
    (("দেখা", "হবে"), &["ইনশাআল্লাহ", "কাল", "সকালে", "পরে"]),
    (("কথা", "হবে"), &["পরে", "রাতে", "কাল"]),
    (("একটু", "পরে"), &["কথা", "ফোন", "আসছি", "দেখছি"]),
];

type FourgramSeed = ((&'static str, &'static str, &'static str), &'static [&'static str]);
type FourgramSeedMap =
    HashMap<(&'static str, &'static str, &'static str), &'static [&'static str], RandomState>;

const BN_FOURGRAM_SEEDS: &[FourgramSeed] = &[
    (("আমি", "এখন", "বাসায়"), &["আছি", "যাচ্ছি", "ফিরছি"]),
    (("আমি", "এখন", "অফিসে"), &["আছি", "যাচ্ছি"]),
    (("সবাই", "কেমন", "আছেন"), &["জানাবেন", "ভাই"]),
    (("একটু", "পরে", "কথা"), &["হবে", "বলছি"]),
];

const EN_BIGRAM_SEEDS: &[(&str, &[&str])] = &[
    ("i", &["am", "have", "will", "think", "need", "want"]),
    ("you", &["are", "can", "have", "will", "know", "want"]),
    ("we", &["are", "can", "will", "have", "need"]),
    ("they", &["are", "will", "have", "can"]),
    ("it", &["is", "was", "will", "works", "looks"]),
    ("this", &["is", "will", "looks", "works"]),
    ("that", &["is", "was", "would", "sounds"]),
    ("there", &["is", "are", "was", "will"]),
    ("how", &["are", "is", "was", "about", "much"]),
    ("what", &["is", "are", "do", "about", "happened"]),
    ("where", &["are", "is", "do", "can"]),
    ("when", &["are", "is", "will", "can", "do"]),
    ("why", &["are", "is", "did", "not"]),
    ("who", &["is", "are", "was", "will"]),
    ("thank", &["you", "god"]),
    ("thanks", &["for", "a", "so", "again"]),
    ("good", &["morning", "night", "evening", "afternoon", "luck", "job"]),
    ("happy", &["birthday", "new", "to", "with"]),
    ("please", &["let", "send", "call", "check", "wait", "share"]),
    ("can", &["you", "i", "we", "not"]),
    ("could", &["you", "please", "i", "we"]),
    ("will", &["be", "do", "you", "call", "send"]),
    ("would", &["you", "be", "like", "love"]),
    ("do", &["you", "not", "it", "this"]),
    ("did", &["you", "not", "it"]),
    ("are", &["you", "we", "they", "available"]),
    ("am", &["good", "fine", "here", "sorry", "going"]),
    ("have", &["a", "to", "you", "been"]),
    ("has", &["been", "to", "a"]),
    ("let", &["me", "us", "know"]),
    ("see", &["you", "soon", "tomorrow"]),
    ("call", &["me", "you", "later"]),
    ("send", &["me", "it", "the"]),
    ("on", &["my", "the", "time", "your"]),
    ("in", &["the", "my", "a", "touch"]),
    ("at", &["home", "work", "the", "night"]),
    ("to", &["be", "do", "see", "go", "you", "the"]),
    ("for", &["you", "the", "me", "now", "sure"]),
    ("with", &["you", "me", "the", "us"]),
    ("from", &["the", "home", "me"]),
    ("very", &["good", "nice", "well", "soon", "much"]),
    ("so", &["much", "good", "happy", "sorry"]),
    ("no", &["problem", "worries", "way"]),
    ("of", &["course", "the", "this"]),
    ("all", &["good", "the", "right", "best"]),
    ("okay", &["thanks", "great", "sure", "no"]),
    ("yes", &["i", "sure", "please", "it"]),
];

const EN_TRIGRAM_SEEDS: &[((&str, &str), &[&str])] = &[
    (("i", "am"), &["good", "fine", "here", "going", "sorry"]),
    (("how", "are"), &["you", "things", "they"]),
    (("thank", "you"), &["so", "very", "for", "bhai"]),
    (("see", "you"), &["soon", "tomorrow", "later", "then"]),
    (("let", "me"), &["know", "check", "see"]),
    (("on", "my"), &["way", "phone"]),
    (("no", "problem"), &["at", "bhai", "thanks"]),
    (("i", "will"), &["be", "call", "send", "check"]),
    (("can", "you"), &["please", "send", "call", "share"]),
    (("have", "a"), &["good", "great", "nice"]),
];

const EN_FOURGRAM_SEEDS: &[FourgramSeed] = &[
    (("how", "are", "you"), &["doing", "today", "feeling"]),
    (("thank", "you", "so"), &["much"]),
    (("i", "will", "let"), &["you"]),
    (("see", "you", "very"), &["soon"]),
    (("i", "am", "on"), &["my"]),
];

struct LanguageBucket {
    bigrams: HashMap<String, Vec<NextWordEntry>, RandomState>,
    trigrams: HashMap<String, Vec<NextWordEntry>, RandomState>,
    fourgrams: HashMap<String, Vec<NextWordEntry>, RandomState>,
    next_seq: u64,
    dirty_updates: u32,
    last_save: Instant,
}

impl LanguageBucket {
    fn new_empty() -> Self {
        Self {
            bigrams: HashMap::with_hasher(RandomState::new()),
            trigrams: HashMap::with_hasher(RandomState::new()),
            fourgrams: HashMap::with_hasher(RandomState::new()),
            next_seq: 0,
            dirty_updates: 0,
            last_save: Instant::now(),
        }
    }

    fn total_keys(&self) -> usize {
        self.bigrams.len() + self.trigrams.len() + self.fourgrams.len()
    }

    fn evict_oldest(&mut self) {
        let total = self.total_keys();
        if total <= EVICT_TARGET_CONTEXT_KEYS {
            return;
        }
        let mut all_keys: Vec<(u64, u8, String)> = Vec::with_capacity(total);
        for (k, v) in &self.bigrams {
            let max_seq = v.iter().map(|e| e.last_seq).max().unwrap_or(0);
            all_keys.push((max_seq, 0, k.clone()));
        }
        for (k, v) in &self.trigrams {
            let max_seq = v.iter().map(|e| e.last_seq).max().unwrap_or(0);
            all_keys.push((max_seq, 1, k.clone()));
        }
        for (k, v) in &self.fourgrams {
            let max_seq = v.iter().map(|e| e.last_seq).max().unwrap_or(0);
            all_keys.push((max_seq, 2, k.clone()));
        }
        all_keys.sort_unstable_by_key(|item| item.0);
        let to_remove = total - EVICT_TARGET_CONTEXT_KEYS;
        for (_, kind, k) in all_keys.into_iter().take(to_remove) {
            match kind {
                0 => {
                    self.bigrams.remove(&k);
                }
                1 => {
                    self.trigrams.remove(&k);
                }
                _ => {
                    self.fourgrams.remove(&k);
                }
            }
        }
    }

    fn merge_from(&mut self, imported: LanguageBucket) {
        self.next_seq = self.next_seq.max(imported.next_seq);
        for (k, entries) in imported.bigrams {
            for e in entries {
                upsert_next_word_entry(&mut self.bigrams, k.clone(), &e.word, e.last_seq, e.count);
            }
        }
        for (k, entries) in imported.trigrams {
            for e in entries {
                upsert_next_word_entry(&mut self.trigrams, k.clone(), &e.word, e.last_seq, e.count);
            }
        }
        for (k, entries) in imported.fourgrams {
            for e in entries {
                upsert_next_word_entry(&mut self.fourgrams, k.clone(), &e.word, e.last_seq, e.count);
            }
        }
        if self.total_keys() > MAX_NEXT_WORD_CONTEXT_KEYS {
            self.evict_oldest();
        }
    }

    fn to_json_value(&self) -> serde_json::Value {
        let encode_map = |map: &HashMap<String, Vec<NextWordEntry>, RandomState>| {
            let mut obj = serde_json::Map::with_capacity(map.len());
            for (k, list) in map {
                let arr = list
                    .iter()
                    .map(|e| serde_json::json!([e.word, e.count, e.last_seq]))
                    .collect();
                obj.insert(k.clone(), serde_json::Value::Array(arr));
            }
            serde_json::Value::Object(obj)
        };

        serde_json::json!({
            "next_seq": self.next_seq,
            "bigrams": encode_map(&self.bigrams),
            "trigrams": encode_map(&self.trigrams),
            "fourgrams": encode_map(&self.fourgrams),
        })
    }

    fn from_json_value(val: &serde_json::Value, lang: &str) -> Result<Self, String> {
        let Some(root) = val.as_object() else {
            return Err("Invalid next-word data".to_string());
        };
        let norm_lang = normalize_lang_code(lang);
        let mut bucket = Self::new_empty();
        bucket.next_seq = root.get("next_seq").and_then(|v| v.as_u64()).unwrap_or(0);

        let parse_section = |section_val: Option<&serde_json::Value>,
                             expected_parts: usize,
                             dest: &mut HashMap<String, Vec<NextWordEntry>, RandomState>,
                             remaining_budget: &mut usize|
         -> Result<(), String> {
            let Some(v) = section_val else {
                return Ok(());
            };
            let Some(obj) = v.as_object() else {
                return Err("Invalid backup context map".to_string());
            };
            for (raw_key, raw_list) in obj {
                if *remaining_budget == 0 {
                    break;
                }
                let Some(norm_key) = normalize_context_key_for_lang(raw_key, expected_parts, &norm_lang) else {
                    continue;
                };
                let Some(arr) = raw_list.as_array() else {
                    continue;
                };
                let mut entries = Vec::with_capacity(arr.len().min(MAX_FOLLOWERS_PER_CONTEXT));
                for row in arr.iter().take(MAX_FOLLOWERS_PER_CONTEXT) {
                    let Some(tuple) = row.as_array() else {
                        continue;
                    };
                    if tuple.len() < 3 {
                        continue;
                    }
                    let Some(raw_word) = tuple[0].as_str() else {
                        continue;
                    };
                    let clean_word = clean_next_word(raw_word, &norm_lang);
                    if clean_word.is_empty() {
                        continue;
                    }
                    let count = tuple[1].as_u64().unwrap_or(1).clamp(1, u32::MAX as u64) as u32;
                    let last_seq = tuple[2].as_u64().unwrap_or(0);
                    entries.push(NextWordEntry {
                        word: clean_word,
                        count,
                        last_seq,
                    });
                }
                if !entries.is_empty() {
                    entries.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| b.last_seq.cmp(&a.last_seq)));
                    dest.insert(norm_key, entries);
                    *remaining_budget = remaining_budget.saturating_sub(1);
                }
            }
            Ok(())
        };

        let mut budget = MAX_NEXT_WORD_CONTEXT_KEYS;
        parse_section(root.get("fourgrams"), 4, &mut bucket.fourgrams, &mut budget)?;
        parse_section(root.get("trigrams"), 3, &mut bucket.trigrams, &mut budget)?;
        parse_section(root.get("bigrams"), 2, &mut bucket.bigrams, &mut budget)?;
        Ok(bucket)
    }

    fn save_atomic_to(&mut self, path: Option<&std::path::Path>) {
        let Some(p) = path else {
            self.dirty_updates = 0;
            self.last_save = Instant::now();
            return;
        };
        let payload = self.to_json_value();
        if let Ok(bytes) = serde_json::to_vec(&payload) {
            let tmp_path = p.with_extension("json.tmp");
            if std::fs::write(&tmp_path, bytes).is_ok() {
                let _ = std::fs::rename(&tmp_path, p);
            }
        }
        self.dirty_updates = 0;
        self.last_save = Instant::now();
    }
}

struct NextWordPredictor {
    buckets: HashMap<String, LanguageBucket, RandomState>,
    bn_bigram_seeds: HashMap<&'static str, &'static [&'static str], RandomState>,
    bn_trigram_seeds: HashMap<(&'static str, &'static str), &'static [&'static str], RandomState>,
    bn_fourgram_seeds: FourgramSeedMap,
    en_bigram_seeds: HashMap<&'static str, &'static [&'static str], RandomState>,
    en_trigram_seeds: HashMap<(&'static str, &'static str), &'static [&'static str], RandomState>,
    en_fourgram_seeds: FourgramSeedMap,
    data_dir: Option<PathBuf>,
}

impl NextWordPredictor {
    fn new(data_dir: Option<PathBuf>) -> Self {
        let mut bn_bigram_seeds = HashMap::with_capacity_and_hasher(BN_BIGRAM_SEEDS.len(), RandomState::new());
        for &(k, vals) in BN_BIGRAM_SEEDS {
            bn_bigram_seeds.insert(k, vals);
        }
        let mut bn_trigram_seeds = HashMap::with_capacity_and_hasher(BN_TRIGRAM_SEEDS.len(), RandomState::new());
        for &(k, vals) in BN_TRIGRAM_SEEDS {
            bn_trigram_seeds.insert(k, vals);
        }
        let mut bn_fourgram_seeds = HashMap::with_capacity_and_hasher(BN_FOURGRAM_SEEDS.len(), RandomState::new());
        for &(k, vals) in BN_FOURGRAM_SEEDS {
            bn_fourgram_seeds.insert(k, vals);
        }
        let mut en_bigram_seeds = HashMap::with_capacity_and_hasher(EN_BIGRAM_SEEDS.len(), RandomState::new());
        for &(k, vals) in EN_BIGRAM_SEEDS {
            en_bigram_seeds.insert(k, vals);
        }
        let mut en_trigram_seeds = HashMap::with_capacity_and_hasher(EN_TRIGRAM_SEEDS.len(), RandomState::new());
        for &(k, vals) in EN_TRIGRAM_SEEDS {
            en_trigram_seeds.insert(k, vals);
        }
        let mut en_fourgram_seeds = HashMap::with_capacity_and_hasher(EN_FOURGRAM_SEEDS.len(), RandomState::new());
        for &(k, vals) in EN_FOURGRAM_SEEDS {
            en_fourgram_seeds.insert(k, vals);
        }

        if let Some(dir) = &data_dir {
            migrate_legacy_next_word_file(dir);
        }

        // Lazy: start with zero language files parsed into RAM until actually needed.
        Self {
            buckets: HashMap::with_hasher(RandomState::new()),
            bn_bigram_seeds,
            bn_trigram_seeds,
            bn_fourgram_seeds,
            en_bigram_seeds,
            en_trigram_seeds,
            en_fourgram_seeds,
            data_dir,
        }
    }

    fn lang_file_path_for(data_dir: Option<&PathBuf>, lang: &str) -> Option<PathBuf> {
        let norm = normalize_lang_code(lang);
        data_dir.map(|d| d.join(format!("{NEXT_WORD_FILE_PREFIX}{norm}{NEXT_WORD_FILE_SUFFIX}")))
    }

    fn ensure_bucket_mut(&mut self, lang: &str) -> &mut LanguageBucket {
        let norm = normalize_lang_code(lang);
        if !self.buckets.contains_key(&norm) {
            let path = Self::lang_file_path_for(self.data_dir.as_ref(), &norm);
            let loaded = load_language_bucket(path.as_deref(), &norm);
            self.buckets.insert(norm.clone(), loaded);
        }
        self.buckets.get_mut(&norm).expect("bucket just inserted")
    }

    fn allocate_seq(&mut self, lang: &str) -> u64 {
        let bucket = self.ensure_bucket_mut(lang);
        bucket.next_seq = bucket.next_seq.saturating_add(1);
        bucket.next_seq
    }

    fn context_scores(
        &mut self,
        prev3: &str,
        prev2: &str,
        prev1: &str,
        language: &str,
    ) -> HashMap<String, u32, RandomState> {
        let lang = normalize_lang_code(language);
        let clean_p1 = clean_context_token(prev1, &lang);
        let mut out: HashMap<String, u32, RandomState> = HashMap::with_hasher(RandomState::new());
        if clean_p1.is_empty() {
            return out;
        }
        let clean_p2 = clean_context_token(prev2, &lang);
        let clean_p3 = clean_context_token(prev3, &lang);

        let _ = self.ensure_bucket_mut(&lang);

        let mut add_score = |word: &str, weight: u32| {
            let key = normalize_context_token_for_score(word, &lang);
            out.entry(key)
                .and_modify(|w| *w = (*w).max(weight))
                .or_insert(weight);
        };

        if let Some(bucket) = self.buckets.get(&lang) {
            if !clean_p3.is_empty() && !clean_p2.is_empty() {
                let four_key = format!("{lang}\t{clean_p3}\t{clean_p2}\t{clean_p1}");
                if let Some(entries) = bucket.fourgrams.get(&four_key) {
                    for e in entries {
                        add_score(&e.word, 120u32.saturating_add(e.count.min(100)));
                    }
                }
            }
            if !clean_p2.is_empty() {
                let tri_key = format!("{lang}\t{clean_p2}\t{clean_p1}");
                if let Some(entries) = bucket.trigrams.get(&tri_key) {
                    for e in entries {
                        add_score(&e.word, 80u32.saturating_add(e.count.min(80)));
                    }
                }
            }
            let bi_key = format!("{lang}\t{clean_p1}");
            if let Some(entries) = bucket.bigrams.get(&bi_key) {
                for e in entries {
                    add_score(&e.word, 50u32.saturating_add(e.count.min(50)));
                }
            }
        }

        if lang == "en" {
            if !clean_p2.is_empty()
                && let Some(vals) = self.en_trigram_seeds.get(&(clean_p2.as_str(), clean_p1.as_str()))
            {
                for (i, &w) in vals.iter().enumerate() {
                    add_score(w, 40u32.saturating_sub(i as u32));
                }
            }
            if let Some(vals) = self.en_bigram_seeds.get(clean_p1.as_str()) {
                for (i, &w) in vals.iter().enumerate() {
                    add_score(w, 25u32.saturating_sub(i as u32));
                }
            }
        } else if lang == "bn" {
            if !clean_p2.is_empty()
                && let Some(vals) = self.bn_trigram_seeds.get(&(clean_p2.as_str(), clean_p1.as_str()))
            {
                for (i, &w) in vals.iter().enumerate() {
                    add_score(w, 40u32.saturating_sub(i as u32));
                }
            }
            if let Some(vals) = self.bn_bigram_seeds.get(clean_p1.as_str()) {
                for (i, &w) in vals.iter().enumerate() {
                    add_score(w, 25u32.saturating_sub(i as u32));
                }
            }
        }
        out
    }

    fn vocab_words(&mut self, language: &str) -> Vec<String> {
        let lang = normalize_lang_code(language);
        let bucket = self.ensure_bucket_mut(&lang);
        let mut seen: HashSet<String, RandomState> = HashSet::with_hasher(RandomState::new());
        let mut out = Vec::with_capacity(128);
        for entries in bucket.bigrams.values().chain(bucket.trigrams.values()) {
            for e in entries {
                if seen.insert(e.word.clone()) {
                    out.push(e.word.clone());
                    if out.len() >= 400 {
                        return out;
                    }
                }
            }
        }
        out
    }

    fn predict(&mut self, prev3: &str, prev2: &str, prev1: &str, language: &str) -> Vec<String> {
        let lang = normalize_lang_code(language);
        let clean_p1 = clean_context_token(prev1, &lang);
        if clean_p1.is_empty() {
            return Vec::new();
        }
        let clean_p2 = clean_context_token(prev2, &lang);
        let clean_p3 = clean_context_token(prev3, &lang);

        let _ = self.ensure_bucket_mut(&lang);

        let mut scored: Vec<(u64, String)> = Vec::with_capacity(32);

        if let Some(bucket) = self.buckets.get(&lang) {
            if !clean_p3.is_empty() && !clean_p2.is_empty() {
                let four_key = format!("{lang}\t{clean_p3}\t{clean_p2}\t{clean_p1}");
                if let Some(entries) = bucket.fourgrams.get(&four_key) {
                    for e in entries {
                        let score = 5_000_000_000u64
                            .saturating_add((e.count as u64).saturating_mul(1_000_000))
                            .saturating_add(e.last_seq.min(999_999));
                        scored.push((score, e.word.clone()));
                    }
                }
            }

            if !clean_p2.is_empty() {
                let tri_key = format!("{lang}\t{clean_p2}\t{clean_p1}");
                if let Some(entries) = bucket.trigrams.get(&tri_key) {
                    for e in entries {
                        let score = 4_000_000_000u64
                            .saturating_add((e.count as u64).saturating_mul(1_000_000))
                            .saturating_add(e.last_seq.min(999_999));
                        scored.push((score, e.word.clone()));
                    }
                }
            }

            let bi_key = format!("{lang}\t{clean_p1}");
            if let Some(entries) = bucket.bigrams.get(&bi_key) {
                for e in entries {
                    let score = 3_000_000_000u64
                        .saturating_add((e.count as u64).saturating_mul(1_000_000))
                        .saturating_add(e.last_seq.min(999_999));
                    scored.push((score, e.word.clone()));
                }
            }
        }

        if lang == "en" {
            if !clean_p3.is_empty()
                && !clean_p2.is_empty()
                && let Some(vals) = self.en_fourgram_seeds.get(&(
                    clean_p3.as_str(),
                    clean_p2.as_str(),
                    clean_p1.as_str(),
                ))
            {
                for (idx, &w) in vals.iter().enumerate() {
                    scored.push((2_500_000_000u64 + (100 - idx as u64), w.to_string()));
                }
            }
            if !clean_p2.is_empty()
                && let Some(vals) = self.en_trigram_seeds.get(&(clean_p2.as_str(), clean_p1.as_str()))
            {
                for (idx, &w) in vals.iter().enumerate() {
                    scored.push((2_000_000_000u64 + (100 - idx as u64), w.to_string()));
                }
            }
            if let Some(vals) = self.en_bigram_seeds.get(clean_p1.as_str()) {
                for (idx, &w) in vals.iter().enumerate() {
                    scored.push((1_000_000_000u64 + (100 - idx as u64), w.to_string()));
                }
            }
        } else if lang == "bn" {
            if !clean_p3.is_empty()
                && !clean_p2.is_empty()
                && let Some(vals) = self.bn_fourgram_seeds.get(&(
                    clean_p3.as_str(),
                    clean_p2.as_str(),
                    clean_p1.as_str(),
                ))
            {
                for (idx, &w) in vals.iter().enumerate() {
                    scored.push((2_500_000_000u64 + (100 - idx as u64), w.to_string()));
                }
            }
            if !clean_p2.is_empty()
                && let Some(vals) = self.bn_trigram_seeds.get(&(clean_p2.as_str(), clean_p1.as_str()))
            {
                for (idx, &w) in vals.iter().enumerate() {
                    scored.push((2_000_000_000u64 + (100 - idx as u64), w.to_string()));
                }
            }
            if let Some(vals) = self.bn_bigram_seeds.get(clean_p1.as_str()) {
                for (idx, &w) in vals.iter().enumerate() {
                    scored.push((1_000_000_000u64 + (100 - idx as u64), w.to_string()));
                }
            }
            if clean_p1.is_ascii() {
                if !clean_p3.is_empty()
                    && !clean_p2.is_empty()
                    && clean_p3.is_ascii()
                    && clean_p2.is_ascii()
                    && let Some(vals) = self.en_fourgram_seeds.get(&(
                        clean_p3.as_str(),
                        clean_p2.as_str(),
                        clean_p1.as_str(),
                    ))
                {
                    for (idx, &w) in vals.iter().enumerate() {
                        scored.push((1_750_000_000u64 + (100 - idx as u64), w.to_string()));
                    }
                }
                if !clean_p2.is_empty()
                    && clean_p2.is_ascii()
                    && let Some(vals) = self.en_trigram_seeds.get(&(clean_p2.as_str(), clean_p1.as_str()))
                {
                    for (idx, &w) in vals.iter().enumerate() {
                        scored.push((1_500_000_000u64 + (100 - idx as u64), w.to_string()));
                    }
                }
                if let Some(vals) = self.en_bigram_seeds.get(clean_p1.as_str()) {
                    for (idx, &w) in vals.iter().enumerate() {
                        scored.push((1_000_000_000u64 + (100 - idx as u64), w.to_string()));
                    }
                }
            }
        }

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut seen: HashSet<String> = HashSet::with_capacity(MAX_NEXT_WORD_SUGGESTIONS * 2);
        let mut results = Vec::with_capacity(MAX_NEXT_WORD_SUGGESTIONS);
        for (_, word) in scored {
            let dedup_key = if word.is_ascii() {
                word.to_ascii_lowercase()
            } else {
                word.clone()
            };
            if dedup_key == clean_p1 || !seen.insert(dedup_key) {
                continue;
            }
            results.push(word);
            if results.len() >= MAX_NEXT_WORD_SUGGESTIONS {
                break;
            }
        }
        results
    }

    fn learn(&mut self, prev3: &str, prev2: &str, prev1: &str, next_word: &str, language: &str) {
        let lang = normalize_lang_code(language);
        let clean_p1 = clean_context_token(prev1, &lang);
        let clean_p2 = clean_context_token(prev2, &lang);
        let clean_p3 = clean_context_token(prev3, &lang);
        let clean_next = clean_next_word(next_word, &lang);
        if clean_p1.is_empty() || clean_next.is_empty() {
            return;
        }
        let next_cmp = if clean_next.is_ascii() {
            clean_next.to_ascii_lowercase()
        } else {
            clean_next.clone()
        };
        if next_cmp == clean_p1 {
            return;
        }

        let path = Self::lang_file_path_for(self.data_dir.as_ref(), &lang);
        let bucket = self.ensure_bucket_mut(&lang);
        bucket.next_seq = bucket.next_seq.saturating_add(1);
        let seq = bucket.next_seq;

        let bi_key = format!("{lang}\t{clean_p1}");
        upsert_next_word_entry(&mut bucket.bigrams, bi_key, &clean_next, seq, 1);

        if !clean_p2.is_empty() {
            let tri_key = format!("{lang}\t{clean_p2}\t{clean_p1}");
            upsert_next_word_entry(&mut bucket.trigrams, tri_key, &clean_next, seq, 1);

            if !clean_p3.is_empty() {
                let four_key = format!("{lang}\t{clean_p3}\t{clean_p2}\t{clean_p1}");
                upsert_next_word_entry(&mut bucket.fourgrams, four_key, &clean_next, seq, 1);
            }
        }

        if bucket.total_keys() > MAX_NEXT_WORD_CONTEXT_KEYS {
            bucket.evict_oldest();
        }

        bucket.dirty_updates = bucket.dirty_updates.saturating_add(1);
        if bucket.dirty_updates >= SAVE_DEBOUNCE_UPDATES
            || bucket.last_save.elapsed() >= Duration::from_secs(SAVE_DEBOUNCE_SECS)
        {
            bucket.save_atomic_to(path.as_deref());
        }
    }

    fn flush_if_dirty(&mut self) {
        let dir = self.data_dir.as_ref();
        for (lang, bucket) in &mut self.buckets {
            if bucket.dirty_updates > 0 {
                let path = Self::lang_file_path_for(dir, lang);
                bucket.save_atomic_to(path.as_deref());
            }
        }
    }

    fn clear_learned(&mut self) {
        self.buckets.clear();
        if let Some(dir) = &self.data_dir {
            remove_all_next_word_files(dir);
        }
    }

    fn reload_from_disk(&mut self) {
        self.buckets.clear();
    }

    fn export_all_languages(&mut self) -> serde_json::Value {
        self.flush_if_dirty();
        let mut out = serde_json::Map::new();

        for (lang, bucket) in &self.buckets {
            if bucket.total_keys() > 0 {
                out.insert(lang.clone(), bucket.to_json_value());
            }
        }

        if let Some(dir) = &self.data_dir {
            for lang in discover_on_disk_langs(dir) {
                if !self.buckets.contains_key(&lang) {
                    let path = Self::lang_file_path_for(Some(dir), &lang);
                    let disk_bucket = load_language_bucket(path.as_deref(), &lang);
                    if disk_bucket.total_keys() > 0 {
                        out.insert(lang, disk_bucket.to_json_value());
                    }
                }
            }
        }

        serde_json::Value::Object(out)
    }

    fn import_profile_section(
        &mut self,
        root_obj: &serde_json::Map<String, serde_json::Value>,
        merge: bool,
    ) -> Result<usize, String> {
        let mut imported_buckets: HashMap<String, LanguageBucket, RandomState> =
            HashMap::with_hasher(RandomState::new());

        if let Some(by_lang_val) = root_obj.get("next_word_by_language") {
            let Some(by_lang_obj) = by_lang_val.as_object() else {
                return Err("Invalid next-word language map".to_string());
            };
            for (raw_lang, lang_val) in by_lang_obj {
                let norm = normalize_lang_code(raw_lang);
                let parsed = LanguageBucket::from_json_value(lang_val, &norm)?;
                if let Some(existing) = imported_buckets.get_mut(&norm) {
                    existing.merge_from(parsed);
                } else {
                    imported_buckets.insert(norm, parsed);
                }
            }
        } else if let Some(v1_val) = root_obj.get("next_word_preferences") {
            imported_buckets = parse_v1_into_language_buckets(v1_val)?;
        }

        if !merge {
            self.buckets.clear();
            if let Some(dir) = &self.data_dir {
                remove_all_next_word_files(dir);
            }
        }

        let dir_clone = self.data_dir.clone();
        for (lang, imported) in imported_buckets {
            let path = Self::lang_file_path_for(dir_clone.as_ref(), &lang);
            if merge {
                let bucket = self.ensure_bucket_mut(&lang);
                bucket.merge_from(imported);
                bucket.save_atomic_to(path.as_deref());
            } else {
                let mut bucket = imported;
                if bucket.total_keys() > MAX_NEXT_WORD_CONTEXT_KEYS {
                    bucket.evict_oldest();
                }
                bucket.save_atomic_to(path.as_deref());
                self.buckets.insert(lang, bucket);
            }
        }

        let mut total_contexts = 0usize;
        let mut counted = HashSet::with_hasher(RandomState::new());
        for (lang, bucket) in &self.buckets {
            total_contexts += bucket.total_keys();
            counted.insert(lang.clone());
        }
        if let Some(dir) = &self.data_dir {
            for lang in discover_on_disk_langs(dir) {
                if !counted.contains(&lang) {
                    let path = Self::lang_file_path_for(Some(dir), &lang);
                    total_contexts += load_language_bucket(path.as_deref(), &lang).total_keys();
                }
            }
        }
        Ok(total_contexts)
    }
}

fn normalize_lang_code(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .take(16)
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if cleaned.is_empty() {
        "bn".to_string()
    } else {
        cleaned
    }
}

fn normalize_context_token_for_score(word: &str, lang: &str) -> String {
    if lang == "en" || word.is_ascii() {
        word.to_ascii_lowercase()
    } else if lang == "bn" {
        normalize_bangla(word)
    } else {
        word.to_string()
    }
}

fn discover_on_disk_langs(dir: &std::path::Path) -> Vec<String> {
    let mut langs = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return langs;
    };
    for entry in entries.flatten() {
        let name_os = entry.file_name();
        let Some(name) = name_os.to_str() else {
            continue;
        };
        if let Some(rest) = name.strip_prefix(NEXT_WORD_FILE_PREFIX)
            && let Some(lang) = rest.strip_suffix(NEXT_WORD_FILE_SUFFIX)
            && !lang.is_empty()
            && name != LEGACY_NEXT_WORD_PREFS_FILENAME
        {
            langs.push(normalize_lang_code(lang));
        }
    }
    langs.sort();
    langs.dedup();
    langs
}

fn remove_all_next_word_files(dir: &std::path::Path) {
    let _ = std::fs::remove_file(dir.join(LEGACY_NEXT_WORD_PREFS_FILENAME));
    let _ = std::fs::remove_file(dir.join("next_word_prefs.json.tmp"));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name_os = entry.file_name();
        let Some(name) = name_os.to_str() else {
            continue;
        };
        if name.starts_with(NEXT_WORD_FILE_PREFIX)
            && (name.ends_with(NEXT_WORD_FILE_SUFFIX) || name.ends_with(".json.tmp"))
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn migrate_legacy_next_word_file(dir: &std::path::Path) {
    let legacy_path = dir.join(LEGACY_NEXT_WORD_PREFS_FILENAME);
    if !legacy_path.is_file() || !discover_on_disk_langs(dir).is_empty() {
        return;
    }
    let Ok(bytes) = std::fs::read(&legacy_path) else {
        return;
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    let Ok(mut buckets) = parse_v1_into_language_buckets(&val) else {
        return;
    };
    let mut all_ok = true;
    for (lang, bucket) in &mut buckets {
        let target = dir.join(format!("{NEXT_WORD_FILE_PREFIX}{lang}{NEXT_WORD_FILE_SUFFIX}"));
        let payload = bucket.to_json_value();
        if let Ok(serialized) = serde_json::to_vec(&payload) {
            let tmp = target.with_extension("json.tmp");
            if std::fs::write(&tmp, serialized).is_ok() {
                if std::fs::rename(&tmp, &target).is_err() {
                    all_ok = false;
                }
            } else {
                all_ok = false;
            }
        }
    }
    if all_ok {
        let _ = std::fs::remove_file(&legacy_path);
    }
}

fn parse_v1_into_language_buckets(
    val: &serde_json::Value,
) -> Result<HashMap<String, LanguageBucket, RandomState>, String> {
    let Some(root) = val.as_object() else {
        return Err("Invalid next-word data".to_string());
    };
    let next_seq = root.get("next_seq").and_then(|v| v.as_u64()).unwrap_or(0);
    let mut per_lang: HashMap<String, LanguageBucket, RandomState> =
        HashMap::with_hasher(RandomState::new());

    let parse_section = |section_val: Option<&serde_json::Value>,
                         expected_parts: usize,
                         kind: u8,
                         dest_map: &mut HashMap<String, LanguageBucket, RandomState>|
     -> Result<(), String> {
        let Some(v) = section_val else {
            return Ok(());
        };
        let Some(obj) = v.as_object() else {
            return Err("Invalid backup context map".to_string());
        };
        for (raw_key, raw_list) in obj {
            let parts: Vec<&str> = raw_key.split('\t').collect();
            if parts.len() != expected_parts {
                continue;
            }
            let lang = normalize_lang_code(parts[0]);
            let Some(norm_key) = normalize_context_key_for_lang(raw_key, expected_parts, &lang) else {
                continue;
            };
            let Some(arr) = raw_list.as_array() else {
                continue;
            };
            let mut entries = Vec::with_capacity(arr.len().min(MAX_FOLLOWERS_PER_CONTEXT));
            for row in arr.iter().take(MAX_FOLLOWERS_PER_CONTEXT) {
                let Some(tuple) = row.as_array() else {
                    continue;
                };
                if tuple.len() < 3 {
                    continue;
                }
                let Some(raw_word) = tuple[0].as_str() else {
                    continue;
                };
                let clean_word = clean_next_word(raw_word, &lang);
                if clean_word.is_empty() {
                    continue;
                }
                let count = tuple[1].as_u64().unwrap_or(1).clamp(1, u32::MAX as u64) as u32;
                let last_seq = tuple[2].as_u64().unwrap_or(0);
                entries.push(NextWordEntry {
                    word: clean_word,
                    count,
                    last_seq,
                });
            }
            if entries.is_empty() {
                continue;
            }
            entries.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| b.last_seq.cmp(&a.last_seq)));
            let bucket = dest_map.entry(lang).or_insert_with(|| {
                let mut b = LanguageBucket::new_empty();
                b.next_seq = next_seq;
                b
            });
            if bucket.total_keys() >= MAX_NEXT_WORD_CONTEXT_KEYS {
                continue;
            }
            match kind {
                0 => {
                    bucket.bigrams.insert(norm_key, entries);
                }
                1 => {
                    bucket.trigrams.insert(norm_key, entries);
                }
                _ => {
                    bucket.fourgrams.insert(norm_key, entries);
                }
            }
        }
        Ok(())
    };

    parse_section(root.get("fourgrams"), 4, 2, &mut per_lang)?;
    parse_section(root.get("trigrams"), 3, 1, &mut per_lang)?;
    parse_section(root.get("bigrams"), 2, 0, &mut per_lang)?;
    Ok(per_lang)
}

fn load_language_bucket(path: Option<&std::path::Path>, lang: &str) -> LanguageBucket {
    let Some(bytes) = path.and_then(|p| std::fs::read(p).ok()) else {
        return LanguageBucket::new_empty();
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return LanguageBucket::new_empty();
    };
    LanguageBucket::from_json_value(&val, lang).unwrap_or_else(|_| LanguageBucket::new_empty())
}

fn normalize_context_key_for_lang(
    raw_key: &str,
    expected_parts: usize,
    target_lang: &str,
) -> Option<String> {
    let parts: Vec<&str> = raw_key.split('\t').collect();
    if parts.len() != expected_parts {
        return None;
    }
    let lang = normalize_lang_code(parts[0]);
    if lang != target_lang {
        return None;
    }
    let mut normalized_parts = Vec::with_capacity(expected_parts);
    normalized_parts.push(lang.clone());
    for token in &parts[1..] {
        let cleaned = clean_context_token(token, &lang);
        if cleaned.is_empty() {
            return None;
        }
        normalized_parts.push(cleaned);
    }
    Some(normalized_parts.join("\t"))
}

fn upsert_next_word_entry(
    map: &mut HashMap<String, Vec<NextWordEntry>, RandomState>,
    key: String,
    word: &str,
    seq: u64,
    add_count: u32,
) {
    let entries = map.entry(key).or_default();
    if let Some(existing) = entries.iter_mut().find(|e| e.word == word) {
        existing.count = existing.count.saturating_add(add_count);
        existing.last_seq = existing.last_seq.max(seq);
    } else {
        entries.push(NextWordEntry {
            word: word.to_string(),
            count: add_count.max(1),
            last_seq: seq,
        });
    }
    entries.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| b.last_seq.cmp(&a.last_seq)));
    if entries.len() > MAX_FOLLOWERS_PER_CONTEXT {
        entries.truncate(MAX_FOLLOWERS_PER_CONTEXT);
    }
}


fn encode_corrections_json(map: &HashMap<String, Vec<NextWordEntry>, RandomState>) -> serde_json::Value {
    let mut obj = serde_json::Map::with_capacity(map.len());
    for (k, list) in map {
        let arr = list
            .iter()
            .map(|e| serde_json::json!([e.word, e.count, e.last_seq]))
            .collect();
        obj.insert(k.clone(), serde_json::Value::Array(arr));
    }
    serde_json::Value::Object(obj)
}

fn upsert_correction_entry(
    map: &mut HashMap<String, Vec<NextWordEntry>, RandomState>,
    key: String,
    word: &str,
    seq: u64,
    add_count: u32,
) {
    let entries = map.entry(key).or_default();
    if let Some(existing) = entries.iter_mut().find(|e| e.word == word) {
        existing.count = existing.count.saturating_add(add_count);
        existing.last_seq = existing.last_seq.max(seq);
    } else {
        entries.push(NextWordEntry {
            word: word.to_string(),
            count: add_count.max(1),
            last_seq: seq,
        });
    }
    entries.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| b.last_seq.cmp(&a.last_seq)));
    if entries.len() > MAX_CORRECTIONS_PER_WORD {
        entries.truncate(MAX_CORRECTIONS_PER_WORD);
    }
}

fn evict_oldest_corrections(map: &mut HashMap<String, Vec<NextWordEntry>, RandomState>) {
    if map.len() <= MAX_CORRECTION_KEYS {
        return;
    }
    let mut keyed: Vec<(u64, String)> = map
        .iter()
        .map(|(k, v)| (v.iter().map(|e| e.last_seq).max().unwrap_or(0), k.clone()))
        .collect();
    keyed.sort_unstable_by_key(|item| item.0);
    let to_remove = map.len() - EVICT_TARGET_CORRECTION_KEYS;
    for (_, k) in keyed.into_iter().take(to_remove) {
        map.remove(&k);
    }
}

fn normalize_correction_key(raw: &str) -> String {
    let trimmed = strip_outer_word_punctuation(raw);
    if trimmed.is_empty() || is_numeric_token(trimmed) {
        return String::new();
    }
    if trimmed.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c)) {
        normalize_bangla(trimmed)
    } else if trimmed.is_ascii() {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}

fn normalize_correction_val(raw: &str) -> String {
    let trimmed = strip_outer_word_punctuation(raw);
    if trimmed.is_empty() || is_numeric_token(trimmed) {
        return String::new();
    }
    if trimmed.chars().any(|c| ('\u{0980}'..='\u{09FF}').contains(&c)) {
        normalize_bangla(trimmed)
    } else if trimmed.is_ascii() {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}

fn parse_corrections_map(val: &serde_json::Value) -> HashMap<String, Vec<NextWordEntry>, RandomState> {
    let mut out = HashMap::with_hasher(RandomState::new());
    let Some(obj) = val.as_object() else {
        return out;
    };
    for (raw_key, raw_list) in obj.iter().take(MAX_CORRECTION_KEYS) {
        let key = normalize_correction_key(raw_key);
        let Some(arr) = raw_list.as_array() else {
            continue;
        };
        if key.is_empty() {
            continue;
        }
        for item in arr.iter().take(MAX_CORRECTIONS_PER_WORD) {
            let Some(tuple) = item.as_array() else {
                continue;
            };
            let Some(raw_w) = tuple.first().and_then(|x| x.as_str()) else {
                continue;
            };
            let val_w = normalize_correction_val(raw_w);
            if val_w.is_empty() {
                continue;
            }
            let count = tuple.get(1).and_then(|x| x.as_u64()).unwrap_or(1).max(1) as u32;
            let last_seq = tuple.get(2).and_then(|x| x.as_u64()).unwrap_or(0);
            upsert_correction_entry(&mut out, key.clone(), &val_w, last_seq, count);
        }
    }
    out
}

type PrefsMaps = (
    HashMap<String, String, RandomState>,
    HashMap<String, u32, RandomState>,
    HashMap<String, Vec<NextWordEntry>, RandomState>,
);

fn parse_typing_prefs_value(val: &serde_json::Value) -> Result<PrefsMaps, String> {
    let Some(root) = val.as_object() else {
        return Err("Invalid typing preferences section".to_string());
    };
    let mut selections = HashMap::with_hasher(RandomState::new());
    let mut prefix_counts = HashMap::with_hasher(RandomState::new());

    if let Some(sel_val) = root.get("selections") {
        let Some(sel_obj) = sel_val.as_object() else {
            return Err("Invalid selections section".to_string());
        };
        for (k, v) in sel_obj.iter().take(MAX_TYPING_IMPORT_ENTRIES) {
            let Some(chosen_raw) = v.as_str() else {
                continue;
            };
            let clean_key = k.trim();
            let clean_val = normalize_bangla(chosen_raw.trim());
            if !clean_key.is_empty() && !clean_val.is_empty() {
                selections.insert(clean_key.to_string(), clean_val);
            }
        }
    }

    if let Some(cnt_val) = root.get("prefix_counts") {
        let Some(cnt_obj) = cnt_val.as_object() else {
            return Err("Invalid prefix counts section".to_string());
        };
        for (k, v) in cnt_obj.iter().take(MAX_TYPING_IMPORT_ENTRIES) {
            let Some(n) = v.as_u64() else {
                continue;
            };
            let clean_key = normalize_bangla(k.trim());
            if !clean_key.is_empty() && n > 0 {
                prefix_counts.insert(clean_key, n.min(u32::MAX as u64) as u32);
            }
        }
    }

    let corrections = root
        .get("corrections")
        .map(parse_corrections_map)
        .unwrap_or_else(|| HashMap::with_hasher(RandomState::new()));

    Ok((selections, prefix_counts, corrections))
}

pub(crate) fn strip_outer_word_punctuation(raw: &str) -> &str {
    const STRIP_CHARS: &[char] = &[
        '.', ',', '?', '!', '।', '॥', '؟', '،', '۔', '٫', '٬',
        ';', ':', '"', '\'', '(', ')', '[', ']', '{', '}',
        '“', '”', '‘', '’', '«', '»', '—', '–', '-', '/', '\\',
    ];
    raw.trim().trim_matches(STRIP_CHARS)
}

pub(crate) fn is_numeric_token(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| {
            c.is_ascii_digit()
                || ('\u{09E6}'..='\u{09EF}').contains(&c)
                || ('\u{0660}'..='\u{0669}').contains(&c)
                || ('\u{06F0}'..='\u{06F9}').contains(&c)
                || ('\u{0966}'..='\u{096F}').contains(&c)
        })
}

fn clean_context_token(raw: &str, lang: &str) -> String {
    let trimmed = strip_outer_word_punctuation(raw);
    if trimmed.is_empty() || is_numeric_token(trimmed) {
        return String::new();
    }
    if lang == "en" || trimmed.is_ascii() {
        trimmed.to_ascii_lowercase()
    } else if lang == "bn" {
        normalize_bangla(trimmed)
    } else {
        trimmed.to_string()
    }
}

fn clean_next_word(raw: &str, lang: &str) -> String {
    let trimmed = strip_outer_word_punctuation(raw);
    if trimmed.is_empty() || is_numeric_token(trimmed) {
        return String::new();
    }
    if lang == "en" || trimmed.is_ascii() {
        trimmed.to_string()
    } else if lang == "bn" {
        normalize_bangla(trimmed)
    } else {
        trimmed.to_string()
    }
}

fn load_prefs(path: Option<&std::path::Path>) -> PrefsMaps {
    let mut selections = HashMap::with_hasher(RandomState::new());
    let mut prefix_counts = HashMap::with_hasher(RandomState::new());
    let mut corrections = HashMap::with_hasher(RandomState::new());

    let Some(bytes) = path.and_then(|p| std::fs::read(p).ok()) else {
        return (selections, prefix_counts, corrections);
    };
    let Ok(serde_json::Value::Object(root)) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return (selections, prefix_counts, corrections);
    };

    if root.contains_key("selections")
        || root.contains_key("prefix_counts")
        || root.contains_key("corrections")
    {
        if let Some(serde_json::Value::Object(sel_obj)) = root.get("selections") {
            for (k, v) in sel_obj {
                if let Some(s) = v.as_str() {
                    selections.insert(k.clone(), s.to_string());
                }
            }
        }
        if let Some(serde_json::Value::Object(cnt_obj)) = root.get("prefix_counts") {
            for (k, v) in cnt_obj {
                if let Some(n) = v.as_u64() {
                    prefix_counts.insert(k.clone(), n.min(u32::MAX as u64) as u32);
                }
            }
        }
        if let Some(corr_val) = root.get("corrections") {
            corrections = parse_corrections_map(corr_val);
        }
    } else {
        // Legacy flat map compatibility
        for (k, v) in root {
            if let Some(s) = v.as_str() {
                selections.insert(k, s.to_string());
            }
        }
    }
    (selections, prefix_counts, corrections)
}

pub(crate) fn encode_bangla_prefix(word: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(word.chars().count());
    let mut has_bengali_char = false;
    for ch in word.chars() {
        let code = ch as u32;
        if (0x0980..=0x09FF).contains(&code) {
            out.push((code - 0x0900) as u8);
            has_bengali_char = true;
        } else if code == 0x200C {
            out.push(0x0C);
        } else {
            return None;
        }
    }
    if has_bengali_char { Some(out) } else { None }
}

pub(crate) fn decode_bangla_bytes(bytes: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(bytes.len() * 3);
    for &b in bytes {
        let ch = if b >= 0x80 {
            char::from_u32(0x0900 + b as u32)?
        } else if b == 0x0C {
            '\u{200C}'
        } else if b == 0x2E {
            '.'
        } else {
            return None;
        };
        out.push(ch);
    }
    Some(out)
}

pub(crate) fn is_common_bangla_word(word: &str) -> bool {
    COMMON_BANGLA_WORDS.binary_search(&word).is_ok()
}

pub(crate) fn morphological_penalty(word: &str) -> u16 {
    const ARCHAIC_OR_HEAVY_SUFFIXES: &[&str] = &[
        "ইতেছি", "ইতেছে", "ইতেছিল", "ইতেছ", "ইয়াছি", "ইয়াছে", "ইয়াছিল", "ইয়াছ",
        "তেছিল", "ছিলাম", "ছিলেন", "ছিলি", "ছিলে", "ছিলুম", "চ্ছিস", "চ্ছিনু",
        "ইতাম", "ইতেন", "ইতিস", "ইতুম", "ইলাম", "ইলেন", "ইলি", "ইলে", "ইলুম",
        "ইবেন", "ইবা", "ইবি", "ইবে", "ইব", "ইও", "ইয়ো", "তিস", "তুম", "লুম", "লেম",
    ];
    let mut pen = 0u16;
    for suf in ARCHAIC_OR_HEAVY_SUFFIXES {
        if word.ends_with(suf) || word.contains("ইতে") || word.contains("ইয়া") {
            pen = pen.saturating_add(30);
            break;
        }
    }
    if ["ং", "ও", "ক", "স"].iter().any(|s| word.ends_with(s)) {
        pen = pen.saturating_add(8);
    }
    pen
}

fn string_vec_to_json(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_string();
    }
    let mut out = String::with_capacity(items.len() * 20);
    out.push('[');
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        push_json_escaped(&mut out, item);
    }
    out.push(']');
    out
}

fn join_base_and_suffix(base: &str, suffix: &str) -> String {
    let Some(base_rmc) = base.chars().last() else {
        return suffix.to_string();
    };
    let Some(suffix_lmc) = suffix.chars().next() else {
        return base.to_string();
    };

    let mut out = String::with_capacity(base.len() + suffix.len() + 3);
    out.push_str(base);
    match base_rmc {
        ch if is_bn_vowel(ch) && is_bn_kar(suffix_lmc) => {
            out.push('য়');
        }
        'ৎ' => {
            out.pop();
            out.push('ত');
        }
        'ং' => {
            out.pop();
            out.push('ঙ');
        }
        _ => {}
    }
    out.push_str(suffix);
    out
}

fn is_bn_vowel(ch: char) -> bool {
    "\u{0985}\u{0986}\u{0987}\u{0988}\u{0989}\u{098A}\u{098B}\u{098F}\u{0990}\u{0993}\u{0994}\u{098C}\u{09E1}\u{09BE}\u{09BF}\u{09C0}\u{09C1}\u{09C2}\u{09C3}\u{09C7}\u{09C8}\u{09CB}\u{09CC}".contains(ch)
}

fn is_bn_kar(ch: char) -> bool {
    "\u{09BE}\u{09BF}\u{09C0}\u{09C1}\u{09C2}\u{09C3}\u{09C7}\u{09C8}\u{09CB}\u{09CC}\u{09C4}".contains(ch)
}

fn push_unique(vec: &mut Vec<RankedWord>, value: RankedWord) {
    if !vec.contains(&value) {
        vec.push(value);
    }
}

fn push_json_escaped(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

struct SplittedString<'a> {
    preceding: Cow<'a, str>,
    word: &'a str,
    trailing: Cow<'a, str>,
}

impl<'a> SplittedString<'a> {
    fn split(input: &'a str, include_colon: bool) -> Self {
        const META: &str = "-]~!@#%&*()_=+[{}'\";<>/?|.,।";

        let Some(first_index) = input.find(|c| !META.contains(c)) else {
            return Self {
                preceding: input.into(),
                word: "",
                trailing: "".into(),
            };
        };
        let (preceding, rest) = input.split_at(first_index);

        let mut escape = false;
        let mut last_index = rest.len();
        for (i, c) in rest.char_indices().rev() {
            if !escape && c == '`' {
                escape = true;
            } else if ((include_colon || escape) && c == ':') || META.contains(c) {
                escape = false;
                last_index = i;
            } else {
                break;
            }
        }
        let (word, trailing) = rest.split_at(last_index);

        Self {
            preceding: preceding.into(),
            word,
            trailing: trailing.into(),
        }
    }

    fn map(&mut self, p: String, t: String) {
        self.preceding = Cow::Owned(p);
        self.trailing = Cow::Owned(t);
    }

    fn preceding(&self) -> &str {
        self.preceding.deref()
    }

    fn word(&self) -> &str {
        self.word
    }

    fn trailing(&self) -> &str {
        self.trailing.deref()
    }
}

fn parse_prev_words_json(raw: &str) -> (String, String, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), String::new(), String::new());
    }
    let Ok(words) = serde_json::from_str::<Vec<String>>(trimmed) else {
        return (String::new(), String::new(), String::new());
    };
    let clean: Vec<String> = words
        .into_iter()
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty())
        .collect();
    match clean.len() {
        0 => (String::new(), String::new(), String::new()),
        1 => (String::new(), String::new(), clean[0].clone()),
        2 => (String::new(), clean[0].clone(), clean[1].clone()),
        n => (clean[n - 3].clone(), clean[n - 2].clone(), clean[n - 1].clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_words_slice_is_strictly_sorted_and_precomposed() {
        for pair in COMMON_BANGLA_WORDS.windows(2) {
            assert!(
                pair[0] < pair[1],
                "COMMON_BANGLA_WORDS out of order: {:?} >= {:?}",
                pair[0],
                pair[1]
            );
        }
        for &w in COMMON_BANGLA_WORDS {
            assert_eq!(normalize_bangla(w), w, "word not precomposed: {}", w);
        }
    }

    #[test]
    fn phonetic_word_suggestions_cover_core_bangla_inputs() {
        let mut engine = BanglaTypingEngine::new("");

        assert!(engine.suggest("ami").iter().any(|w| w == "আমি"));
        assert_eq!(engine.suggest("ami")[0], "আমি");
        assert!(engine.suggest("bangla").iter().any(|w| w == "বাংলা"));
        assert!(engine.suggest("banglay").iter().any(|w| w == "বাংলায়"));
        assert!(engine.suggest("desh").iter().any(|w| w == "দেশ"));
        assert!(engine.suggest("bikolpo").iter().any(|w| w == "বিকল্প"));
        assert!(engine.suggest("Taka").iter().any(|w| w == "টাকা"));
        assert!(engine.suggest("Dhaka").iter().any(|w| w == "ঢাকা"));
        assert!(engine.suggest("shonar").iter().any(|w| w == "সোনার"));
        assert!(engine.suggest("ksh").iter().any(|w| w == "ক্ষ"));
        assert!(engine.suggest("ng").iter().any(|w| w == "ং" || w == "ঙ"));
        assert!(engine.suggest("facebook").iter().any(|w| w == "ফেসবুক"));
    }

    #[test]
    fn punctuation_numbers_and_edge_inputs_behave_cleanly() {
        let mut engine = BanglaTypingEngine::new("");
        assert!(engine.suggest("").is_empty());
        assert_eq!(engine.suggest("123")[0], "১২৩");
        assert_eq!(engine.suggest(".")[0], "।");
        assert!(engine.suggest("(ami)").iter().any(|w| w == "(আমি)"));
    }

    #[test]
    fn learn_promotes_selected_candidate_to_first() {
        let mut engine = BanglaTypingEngine::new("");
        engine.learn("sesh", "শেষ");
        let ranked = engine.suggest("sesh");
        assert_eq!(ranked[0], "শেষ");
    }

    #[test]
    fn bangla_prefix_completions_return_relevant_words_and_normalize_nfd() {
        let engine = BanglaTypingEngine::new("");

        assert!(engine.predict_bangla("বাং").iter().any(|w| w == "বাংলা"));
        assert!(engine.predict_bangla("বিক").iter().any(|w| w == "বিকল্প"));

        // Both precomposed (ড় = U+09DC) and decomposed (ড + ়) must yield the same completions.
        let precomposed = engine.predict_bangla("পড়া");
        let decomposed = engine.predict_bangla("পড়া");
        assert_eq!(precomposed, decomposed);
        assert!(precomposed.iter().any(|w| w == "পড়াশোনা" || w == "পড়ালেখা"));

        assert!(engine.predict_bangla("").is_empty());
        assert!(engine.predict_bangla("   ").is_empty());
        assert!(engine.predict_bangla("bangla").is_empty());
        assert!(engine.predict_bangla("123").is_empty());
    }

    #[test]
    fn phonetic_suggestions_append_deduped_completions_after_direct_candidates() {
        let mut engine = BanglaTypingEngine::new("");
        let results = engine.suggest("pora");

        let direct_pos = results.iter().position(|w| w == "পরা" || w == "পড়া").unwrap();
        let comp_pos = results
            .iter()
            .position(|w| w == "পড়াশোনা" || w == "পরামর্শ" || w == "পড়ালেখা" || w == "পরাগ")
            .expect("expected longer prefix completion in suggest(\"pora\")");
        assert!(direct_pos < comp_pos, "completions must follow direct candidates: {:?}", results);

        // Ensure zero duplicates.
        let unique: HashSet<&String> = results.iter().collect();
        assert_eq!(unique.len(), results.len(), "duplicate items in {:?}", results);
    }

    #[test]
    fn learning_longer_prefix_completion_does_not_hijack_exact_phonetic_first() {
        let mut engine = BanglaTypingEngine::new("");
        let initial_first = engine.suggest("pora")[0].clone();

        engine.learn("pora", "পড়াশোনা");

        let after_first = engine.suggest("pora")[0].clone();
        assert_eq!(after_first, initial_first);
        assert_ne!(after_first, "পড়াশোনা");
        assert_eq!(engine.predict_bangla("পড়া")[0], "পড়াশোনা");
    }

    #[test]
    fn bn_and_en_static_seeds_are_precomposed_and_predict_naturally() {
        for &(k, vals) in BN_BIGRAM_SEEDS {
            assert_eq!(normalize_bangla(k), k, "BN seed key not precomposed: {}", k);
            for &v in vals {
                assert_eq!(normalize_bangla(v), v, "BN seed val not precomposed: {}", v);
            }
        }
        for &((k2, k1), vals) in BN_TRIGRAM_SEEDS {
            assert_eq!(normalize_bangla(k2), k2);
            assert_eq!(normalize_bangla(k1), k1);
            for &v in vals {
                assert_eq!(normalize_bangla(v), v);
            }
        }

        let mut engine = BanglaTypingEngine::new("");
        let bn_preds = engine.predict_next("", "", "আমি", "bn");
        assert!(!bn_preds.is_empty());
        assert!(bn_preds.iter().any(|w| w == "ভালো" || w == "এখন"));

        let en_preds = engine.predict_next("", "", "Thank", "en");
        assert!(en_preds.iter().any(|w| w == "you"));
    }

    #[test]
    fn adaptive_next_word_learning_prioritizes_trigrams_and_fourgrams_and_clears_cleanly() {
        let mut engine = BanglaTypingEngine::new("");

        // Learn a repeated generic bigram ("আজকে" -> "অনেক")
        engine.learn_sequence("", "", "আজকে", "অনেক", "bn");
        engine.learn_sequence("", "", "আজকে", "অনেক", "bn");

        // Learn a word once ("আজকে" -> "মিটিং") and verify it surfaces for "আজকে"
        engine.learn_sequence("", "", "আজকে", "মিটিং", "bn");
        let after_bigram = engine.predict_next("", "", "আজকে", "bn");
        assert!(after_bigram.iter().any(|w| w == "মিটিং"));

        // Learn a specific trigram ("আমি", "আজকে") -> "ব্যস্ত" and verify trigram beats generic bigram!
        engine.learn_sequence("", "আমি", "আজকে", "ব্যস্ত", "bn");
        let after_trigram = engine.predict_next("", "আমি", "আজকে", "bn");
        assert_eq!(after_trigram[0], "ব্যস্ত");

        // Learn a 4-gram ("আমি", "এখন", "বাসায়") -> "আছি" while generic bigram "বাসায়" -> "যাব" has count 2
        engine.learn_sequence("", "", "বাসায়", "যাব", "bn");
        engine.learn_sequence("", "", "বাসায়", "যাব", "bn");
        engine.learn_sequence("আমি", "এখন", "বাসায়", "আছি", "bn");
        let after_fourgram = engine.predict_next("আমি", "এখন", "বাসায়", "bn");
        assert_eq!(after_fourgram[0], "আছি");

        // Clearing learned removes personal entries while keeping static seeds intact.
        engine.clear_learned();
        let after_clear = engine.predict_next("", "আমি", "আজকে", "bn");
        assert!(!after_clear.iter().any(|w| w == "মিটিং" || w == "ব্যস্ত"));
        assert!(!engine.predict_next("", "", "আমি", "bn").is_empty());
        assert!(engine.predict_next("", "", "Thank", "en").iter().any(|w| w == "you"));
    }

    #[test]
    fn profile_export_import_merge_replace_and_validation_work_cleanly() {
        let mut engine = BanglaTypingEngine::new("");
        engine.learn("sesh", "শেষ");
        engine.learn("pora", "পড়াশোনা");
        engine.learn_sequence("আমি", "এখন", "বাসায়", "পৌঁছেছি", "bn");
        engine.learn_sequence("", "I", "prefer", "Rust", "en");

        let exported = engine.export_profile();
        engine.clear_learned();
        assert_ne!(
            engine.predict_next("আমি", "এখন", "বাসায়", "bn").first().map(String::as_str),
            Some("পৌঁছেছি")
        );

        // Invalid / oversized / unsupported schema payloads must fail safely without mutating state.
        assert!(engine.import_profile("", false).is_err());
        assert!(engine.import_profile("{bad json", false).is_err());
        assert!(engine.import_profile(r#"{"schema_version":99,"typing_preferences":{},"next_word_preferences":{}}"#, false).is_err());
        let oversized = "x".repeat(MAX_PROFILE_PAYLOAD_BYTES + 16);
        assert!(engine.import_profile(&oversized, false).is_err());

        // Round-trip restore (replace) restores typing prefs + 4-gram/trigram/bigram predictions.
        let stats = engine.import_profile(&exported, false).expect("valid export should import");
        assert!(stats.typing_prefs_count >= 2);
        assert!(stats.next_word_contexts_count >= 2);
        assert_eq!(engine.suggest("sesh")[0], "শেষ");
        assert_eq!(engine.predict_next("আমি", "এখন", "বাসায়", "bn")[0], "পৌঁছেছি");
        assert_eq!(engine.predict_next("", "I", "prefer", "en")[0], "Rust");

        // Smart merge retains new local words while combining imported words.
        engine.learn_sequence("", "", "আজকে", "ক্লাস", "bn");
        let merge_stats = engine.import_profile(&exported, true).expect("merge should succeed");
        assert!(merge_stats.next_word_contexts_count >= stats.next_word_contexts_count);
        assert!(engine.predict_next("", "", "আজকে", "bn").iter().any(|w| w == "ক্লাস"));
        assert_eq!(engine.predict_next("আমি", "এখন", "বাসায়", "bn")[0], "পৌঁছেছি");

        // Replace overwrites existing learned data cleanly.
        engine.import_profile(&exported, false).expect("replace should succeed");
        assert!(!engine.predict_next("", "", "আজকে", "bn").iter().any(|w| w == "ক্লাস"));
        assert_eq!(engine.predict_next("আমি", "এখন", "বাসায়", "bn")[0], "পৌঁছেছি");
    }

    #[test]
    fn corrector_fixes_bangla_and_english_voice_mistakes() {
        let mut engine = BanglaTypingEngine::new("");

        // Context-aware Bangla homophone fix: "আমি" + "বাত" -> "ভাত" near top.
        let bat_fixes = engine.correct_word("বাত", "", "", "আমি", "bn");
        assert!(!bat_fixes.is_empty(), "expected corrections for বাত");
        assert!(bat_fixes.iter().take(2).any(|w| w == "ভাত"), "got {bat_fixes:?}");
        assert!(!bat_fixes.iter().any(|w| w == "বাত"));

        // Classic Bangla voice homophones & spelling mistakes.
        assert!(engine.correct_word("আসা", "", "", "", "bn").iter().any(|w| w == "আশা"));
        assert!(engine.correct_word("কারন", "", "", "", "bn").iter().any(|w| w == "কারণ"));
        assert!(engine.correct_word("পরা", "", "", "", "bn").iter().any(|w| w == "পড়া"));
        assert!(engine.correct_word("সোনা", "", "", "", "bn").iter().any(|w| w == "শোনা"));
        assert!(engine.correct_word("চাদ", "", "", "", "bn").iter().any(|w| w == "চাঁদ"));

        // English homophones, phonetic fixes & case preservation.
        assert!(engine.correct_word("there", "", "", "", "en").iter().any(|w| w == "their"));
        let wright_fixes = engine.correct_word("wright", "", "", "", "en");
        assert!(wright_fixes.iter().any(|w| w == "right" || w == "write"), "got {wright_fixes:?}");
        assert!(engine.correct_word("There", "", "", "", "en").iter().any(|w| w == "Their"));
        assert_eq!(engine.correct_word("recieve", "", "", "", "en")[0], "receive");
        assert_eq!(engine.correct_word("tomorow", "", "", "", "en")[0], "tomorrow");
        assert_eq!(engine.correct_word("definately", "", "", "", "en")[0], "definitely");
        assert!(engine.correct_word("peace", "", "", "", "en").iter().any(|w| w == "piece"));
        assert!(engine.correct_word("Here", "", "", "", "en").iter().any(|w| w == "Hear"));
        assert!(engine.correct_word("dont", "", "", "", "en").iter().any(|w| w == "don't"));
        assert!(engine.correct_word("they’re", "", "", "", "bn").iter().any(|w| w == "there"));

        // Arabic & Hindi graceful learned-vocabulary Pick-to-Fix.
        assert!(engine.correct_word("مرحبا", "", "", "", "ar").is_empty());
        engine.learn_sequence("", "", "أهلا", "مرحباً", "ar");
        let ar_fixes = engine.correct_word("مرحبا", "", "", "أهلا", "ar");
        assert!(ar_fixes.iter().any(|w| w == "مرحباً"));
        engine.learn_correction("नमसते", "नमस्ते", "", "", "", "hi");
        assert_eq!(engine.correct_word("नमसते", "", "", "", "hi")[0], "नमस्ते");

        // Empty, numeric, and punctuation inputs return empty.
        assert!(engine.correct_word("", "", "", "", "bn").is_empty());
        assert!(engine.correct_word("1234", "", "", "", "en").is_empty());
        assert!(engine.correct_word("১২৩৪", "", "", "", "bn").is_empty());

        // Learned corrections persist across export/clear/import and outrank defaults.
        engine.learn_correction("বাত", "বাদ", "", "", "", "bn");
        let after_learn = engine.correct_word("বাত", "", "", "", "bn");
        assert_eq!(after_learn[0], "বাদ");

        let exported = engine.export_profile();
        engine.clear_learned();
        engine.import_profile(&exported, false).expect("import should succeed");
        let after_restore = engine.correct_word("বাত", "", "", "", "bn");
        assert_eq!(after_restore[0], "বাদ");
    }

    #[test]
    fn per_language_lazy_buckets_isolate_10k_caps_and_migrate_legacy_v1() {
        let base = std::env::current_dir()
            .unwrap()
            .join("../.tmp/test_per_lang_buckets");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let data_dir = base.to_str().unwrap();

        let v1_next = serde_json::json!({
            "next_seq": 10,
            "bigrams": {
                "bn\tআমি": [["খাব", 3, 5]],
                "ar\tالسلام": [["عليكم", 4, 8]],
                "ur\tکیا": [["حال", 2, 9]]
            },
            "trigrams": {},
            "fourgrams": {}
        });
        std::fs::write(base.join("next_word_prefs.json"), serde_json::to_vec(&v1_next).unwrap())
            .unwrap();

        {
            let mut engine = BanglaTypingEngine::new(data_dir);
            assert!(!base.join("next_word_prefs.json").exists(), "legacy file should be migrated");
            assert!(base.join("next_word_bn.json").is_file());
            assert!(base.join("next_word_ar.json").is_file());
            assert!(base.join("next_word_ur.json").is_file());
            assert!(engine.next_word.buckets.is_empty());

            assert_eq!(engine.predict_next("", "", "السلام", "ar")[0], "عليكم");
            assert!(engine.next_word.buckets.contains_key("ar"));
            assert!(!engine.next_word.buckets.contains_key("bn"));

            assert_eq!(engine.predict_next("", "", "کیا", "ur")[0], "حال");
            engine.learn_sequence("", "", "नमस्ते", "भाई", "hi");
            engine.flush();
            assert!(base.join("next_word_hi.json").is_file());

            for i in 0..10_050u32 {
                let p1 = format!("শব্দ{i}");
                engine.learn_sequence("", "", &p1, "পরের", "bn");
            }
            assert!(
                engine.next_word.buckets.get("bn").unwrap().total_keys() <= MAX_NEXT_WORD_CONTEXT_KEYS
            );
            assert_eq!(engine.predict_next("", "", "السلام", "ar")[0], "عليكم");
            assert_eq!(engine.predict_next("", "", "کیا", "ur")[0], "حال");
            assert_eq!(engine.predict_next("", "", "नमस्ते", "hi")[0], "भाई");

            let exported_v2 = engine.export_profile();
            engine.clear_learned();
            assert!(!base.join("next_word_ar.json").exists());
            assert!(engine.predict_next("", "", "السلام", "ar").is_empty());

            let stats = engine.import_profile(&exported_v2, false).expect("v2 import should pass");
            assert!(stats.next_word_contexts_count > 100);
            assert_eq!(engine.predict_next("", "", "السلام", "ar")[0], "عليكم");
            assert_eq!(engine.predict_next("", "", "کیا", "ur")[0], "حال");
            assert_eq!(engine.predict_next("", "", "नमस्ते", "hi")[0], "भाई");

            let legacy_payload = serde_json::json!({
                "schema_version": 1,
                "typing_preferences": {},
                "next_word_preferences": v1_next
            })
            .to_string();
            engine.import_profile(&legacy_payload, true).expect("v1 merge should pass");
            assert_eq!(engine.predict_next("", "", "আমি", "bn")[0], "খাব");
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn hindi_phonetic_conversions_learning_and_backup_round_trip_work() {
        let base = std::env::temp_dir().join(format!(
            "bikolpo_hindi_test_{}_{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let data_dir = base.to_str().unwrap();

        let mut engine = BanglaTypingEngine::new(data_dir);
        assert!(engine.suggest_hindi("namaste").iter().any(|w| w == "नमस्ते"));
        assert!(engine.suggest_hindi("bharat").iter().any(|w| w == "भारत"));
        assert!(engine.suggest_hindi("kya").iter().any(|w| w == "क्या"));
        assert!(engine.suggest_hindi("kaise").iter().any(|w| w == "कैसे"));
        assert!(engine.suggest_hindi("aap").iter().any(|w| w == "आप"));
        assert!(engine.suggest_hindi("shukriya").iter().any(|w| w == "शुक्रिया"));
        assert!(engine.suggest_hindi("dhanyavaad").iter().any(|w| w == "धन्यवाद"));
        assert!(engine.suggest_hindi("achha").iter().any(|w| w == "अच्छा"));
        assert!(engine.suggest_hindi("kyunki").iter().any(|w| w == "क्योंकि"));
        assert!(
            engine
                .suggest_hindi("zindagi")
                .iter()
                .any(|w| w == "जिंदगी" || w == "ज़िंदगी")
        );
        // Prefix completion via hindi_roman.fst
        assert!(engine.suggest_hindi("namas").iter().any(|w| w == "नमस्ते"));

        // Learning custom Hindi choice persists across reload and export/import
        engine.learn_hindi("hindi", "हिंदी");
        assert_eq!(engine.suggest_hindi("hindi")[0], "हिंदी");
        assert!(base.join("hindi_typing_prefs.json").is_file());

        let exported = engine.export_profile();
        engine.clear_learned();
        assert!(!base.join("hindi_typing_prefs.json").exists());

        engine.import_profile(&exported, false).expect("hindi profile restore should succeed");
        assert_eq!(engine.suggest_hindi("hindi")[0], "हिंदी");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn urdu_fst_must_hits_oov_fallback_learning_and_backup_round_trip_work() {
        let base = std::env::temp_dir().join(format!(
            "bikolpo_urdu_test_{}_{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir_all(&base).unwrap();
        let data_dir = base.to_str().unwrap();

        let mut engine = BanglaTypingEngine::new(data_dir);
        assert_eq!(engine.suggest_urdu("shukriya").first().map(String::as_str), Some("شکریہ"));
        assert_eq!(engine.suggest_urdu("pakistan").first().map(String::as_str), Some("پاکستان"));
        assert_eq!(engine.suggest_urdu("waqt").first().map(String::as_str), Some("وقت"));
        assert_eq!(engine.suggest_urdu("mohabbat").first().map(String::as_str), Some("محبت"));
        assert_eq!(engine.suggest_urdu("theek").first().map(String::as_str), Some("ٹھیک"));
        assert_eq!(engine.suggest_urdu("kya").first().map(String::as_str), Some("کیا"));
        assert_eq!(engine.suggest_urdu("inshallah").first().map(String::as_str), Some("انشاءاللہ"));

        // Prefix completion via urdu_roman.fst
        assert!(engine.suggest_urdu("shukr").iter().any(|w| w == "شکریہ"));
        assert!(engine.suggest_urdu("paki").iter().any(|w| w == "پاکستان"));

        // OOV proper nouns & names always return clean non-empty Urdu candidates
        let lahore = engine.suggest_urdu("lahore");
        assert!(!lahore.is_empty());
        let dhaka = engine.suggest_urdu("dhaka");
        assert!(!dhaka.is_empty());
        let sajjad = engine.suggest_urdu("sajjad");
        assert!(!sajjad.is_empty());
        let mirpur = engine.suggest_urdu("mirpur");
        assert!(!mirpur.is_empty());

        // Learning custom Urdu choice persists across reload and export/import
        engine.learn_urdu("inshallah", "ان شاء اللہ");
        assert_eq!(engine.suggest_urdu("inshallah")[0], "ان شاء اللہ");
        assert!(base.join("urdu_typing_prefs.json").is_file());

        let exported = engine.export_profile();
        assert!(exported.contains("urdu_typing_preferences"));
        engine.clear_learned();
        assert!(!base.join("urdu_typing_prefs.json").exists());

        engine.import_profile(&exported, false).expect("urdu profile restore should succeed");
        assert_eq!(engine.suggest_urdu("inshallah")[0], "ان شاء اللہ");

        // Backward compatibility: older backup without urdu_typing_preferences imports cleanly
        let legacy = serde_json::json!({
            "schema_version": 2,
            "typing_preferences": {},
            "next_word_by_language": {}
        })
        .to_string();
        engine.import_profile(&legacy, true).expect("legacy backup without urdu key should succeed");
        assert_eq!(engine.suggest_urdu("inshallah")[0], "ان شاء اللہ");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn english_typing_suggestions_cover_prefixes_typos_contractions_casing_and_context() {
        let mut engine = BanglaTypingEngine::new("");

        // Prefix completion
        let tomor = engine.suggest_english("tomor", "[]");
        assert_eq!(tomor.first().map(String::as_str), Some("tomorrow"));
        let hel = engine.suggest_english("hel", "[]");
        assert!(hel.iter().any(|w| w == "hello"));
        assert!(hel.iter().any(|w| w == "help"));

        // Typo correction
        assert_eq!(
            engine.suggest_english("recieve", "[]").first().map(String::as_str),
            Some("receive")
        );
        assert_eq!(
            engine.suggest_english("teh", "[]").first().map(String::as_str),
            Some("the")
        );
        assert_eq!(
            engine.suggest_english("definately", "[]").first().map(String::as_str),
            Some("definitely")
        );

        // Contractions
        assert_eq!(
            engine.suggest_english("dont", "[]").first().map(String::as_str),
            Some("don't")
        );
        assert_eq!(
            engine.suggest_english("im", "[]").first().map(String::as_str),
            Some("I'm")
        );

        // Casing preservation
        let hel_title = engine.suggest_english("Hel", "[]");
        assert!(hel_title.iter().any(|w| w == "Hello"));
        let hel_caps = engine.suggest_english("HEL", "[]");
        assert!(hel_caps.iter().any(|w| w == "HELLO"));

        // Context-boosted ranking + idle post-space next-word fallback
        engine.learn_sequence("I", "will", "call", "tomorrow", "en");
        engine.learn_sequence("I", "will", "call", "tomorrow", "en");
        engine.learn_sequence("I", "will", "call", "tomorrow", "en");
        let idle = engine.suggest_english("", r#"["I","will","call"]"#);
        assert_eq!(idle.first().map(String::as_str), Some("tomorrow"));
        let ctx_prefix = engine.suggest_english("to", r#"["I","will","call"]"#);
        assert_eq!(ctx_prefix.first().map(String::as_str), Some("tomorrow"));
    }
}
