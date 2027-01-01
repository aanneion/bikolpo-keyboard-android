use std::collections::{HashMap, HashSet};
use std::hash::RandomState;
use std::path::{Path, PathBuf};

use fst::{IntoStreamer, Map, Streamer};

const HINDI_PREFS_FILE_NAME: &str = "hindi_typing_prefs.json";
const MAX_HINDI_SUGGESTIONS: usize = 6;
const MAX_HINDI_BEAMS: usize = 24;
const MAX_HINDI_PREFIX_SCAN: usize = 256;
const MAX_HINDI_IMPORT_ENTRIES: usize = 50_000;

static HINDI_ROMAN_FST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hindi_roman.fst"));

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrevKind {
    Start,
    Consonant,
    VowelOrMark,
    Other,
}

#[derive(Clone)]
struct PhoneticBeam {
    text: String,
    prev: PrevKind,
    cost: u16,
}

pub struct HindiPhoneticEngine {
    fst: Map<&'static [u8]>,
    selections: HashMap<String, String, RandomState>,
    prefs_path: Option<PathBuf>,
}

impl HindiPhoneticEngine {
    pub fn new(data_dir: Option<&Path>) -> Self {
        let fst = Map::new(HINDI_ROMAN_FST).expect("valid embedded hindi_roman.fst");
        let prefs_path = data_dir.map(|d| d.join(HINDI_PREFS_FILE_NAME));
        let selections = load_hindi_prefs(prefs_path.as_deref());
        Self {
            fst,
            selections,
            prefs_path,
        }
    }

    pub fn reload_from_disk(&mut self) {
        self.selections = load_hindi_prefs(self.prefs_path.as_deref());
    }

    pub fn clear_learned(&mut self) {
        self.selections.clear();
        if let Some(path) = &self.prefs_path {
            let _ = std::fs::remove_file(path);
            let _ = std::fs::remove_file(path.with_extension("json.tmp"));
        }
    }

    pub fn export_selections(&self) -> serde_json::Value {
        serde_json::json!(self.selections)
    }

    pub fn import_selections(
        &mut self,
        val: Option<&serde_json::Value>,
        merge: bool,
    ) -> Result<usize, String> {
        let mut parsed = HashMap::with_hasher(RandomState::new());
        if let Some(v) = val {
            let Some(obj) = v.as_object() else {
                return Err("Invalid Hindi selections section".to_string());
            };
            for (k, raw) in obj.iter().take(MAX_HINDI_IMPORT_ENTRIES) {
                let Some(word) = raw.as_str() else {
                    continue;
                };
                let clean_key = sanitize_ascii_key(k);
                let clean_word = word.trim();
                if !clean_key.is_empty() && !clean_word.is_empty() {
                    parsed.insert(clean_key, clean_word.to_string());
                }
            }
        }
        if merge {
            for (k, v) in parsed {
                self.selections.entry(k).or_insert(v);
            }
        } else {
            self.selections = parsed;
        }
        self.save_prefs();
        Ok(self.selections.len())
    }

    pub fn learn(&mut self, ascii_input: &str, chosen_word: &str) {
        let key = sanitize_ascii_key(ascii_input);
        let word = chosen_word.trim();
        if key.is_empty() || word.is_empty() {
            return;
        }
        if self.selections.get(&key).is_some_and(|w| w == word) {
            return;
        }
        self.selections.insert(key, word.to_string());
        self.save_prefs();
    }

    pub fn suggest(&self, ascii_input: &str) -> Vec<String> {
        let trimmed = ascii_input.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }
        let lookup_key = sanitize_ascii_key(trimmed);
        let roman_lower: String = lookup_key
            .chars()
            .filter(|c| c.is_ascii_alphabetic())
            .map(|c| c.to_ascii_lowercase())
            .collect();

        let mut scored: Vec<(i64, String)> = Vec::with_capacity(24);

        // 1. Learned user preferences (highest priority)
        if let Some(pref) = self.selections.get(&lookup_key) {
            scored.push((10_000_000, pref.clone()));
        } else if !roman_lower.is_empty()
            && let Some(pref) = self.selections.get(&roman_lower)
        {
            scored.push((9_500_000, pref.clone()));
        }

        // 2. Exact FST matches (<roman_lower>\t<hindi_word>)
        let mut exact_count = 0usize;
        if !roman_lower.is_empty() {
            let mut exact_start = Vec::with_capacity(roman_lower.len() + 1);
            exact_start.extend_from_slice(roman_lower.as_bytes());
            exact_start.push(b'\t');

            let mut exact_end = Vec::with_capacity(roman_lower.len() + 1);
            exact_end.extend_from_slice(roman_lower.as_bytes());
            exact_end.push(b'\n');

            let mut stream = self.fst.range().ge(&exact_start).lt(&exact_end).into_stream();
            while let Some((key_bytes, fst_score)) = stream.next() {
                if let Some(tab_pos) = key_bytes.iter().position(|&b| b == b'\t')
                    && let Ok(word) = std::str::from_utf8(&key_bytes[tab_pos + 1..])
                {
                    exact_count += 1;
                    scored.push((1_000_000 + (fst_score as i64) * 1_000, word.to_string()));
                }
            }
        }

        // Exact curated Hinglish spellings fallback if FST had none or for short particles.
        for &(hinglish, words) in HINGLISH_EXACT_WORDS {
            if hinglish == roman_lower {
                for (idx, &w) in words.iter().enumerate() {
                    scored.push((800_000 - (idx as i64 * 50), w.to_string()));
                }
            }
        }

        // 3. Prefix completions for inputs >= 3 chars when exact matches < 5
        if roman_lower.len() >= 3
            && exact_count < 5
            && let Some(upper) = ascii_prefix_upper_bound(&roman_lower)
        {
            let mut stream = self.fst.range().ge(roman_lower.as_bytes()).lt(&upper).into_stream();
            let mut scanned = 0usize;
            while let Some((key_bytes, fst_score)) = stream.next() {
                scanned += 1;
                if scanned > MAX_HINDI_PREFIX_SCAN {
                    break;
                }
                if let Some(tab_pos) = key_bytes.iter().position(|&b| b == b'\t')
                    && tab_pos > roman_lower.len()
                    && let Ok(word) = std::str::from_utf8(&key_bytes[tab_pos + 1..])
                {
                    let len_diff = (tab_pos - roman_lower.len()) as i64;
                    let score = 100_000 + (fst_score as i64) * 1_000 - len_diff * 500;
                    scored.push((score, word.to_string()));
                }
            }
        }

        // 4. Rule-based multi-beam Hinglish -> Devanagari fallback.
        let rule_outputs = convert_hinglish_beams(trimmed);
        for (idx, (word, cost)) in rule_outputs.into_iter().enumerate() {
            let common_boost = if is_common_hindi_word(&word) { 10_000 } else { 0 };
            let score = common_boost + 1_000 - (cost as i64 * 40) - (idx as i64);
            scored.push((score, word));
        }

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut seen: HashSet<String> = HashSet::with_capacity(MAX_HINDI_SUGGESTIONS * 2);
        let mut out = Vec::with_capacity(MAX_HINDI_SUGGESTIONS);
        for (_, word) in scored {
            if !word.is_empty() && seen.insert(word.clone()) {
                out.push(word);
                if out.len() >= MAX_HINDI_SUGGESTIONS {
                    break;
                }
            }
        }
        out
    }

    fn save_prefs(&self) {
        let Some(path) = &self.prefs_path else {
            return;
        };
        if let Ok(bytes) = serde_json::to_vec(&self.selections) {
            let tmp_path = path.with_extension("json.tmp");
            if std::fs::write(&tmp_path, bytes).is_ok() {
                let _ = std::fs::rename(&tmp_path, path);
            }
        }
    }
}

fn sanitize_ascii_key(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '\'' || *c == '-')
        .collect()
}

fn ascii_prefix_upper_bound(prefix: &str) -> Option<Vec<u8>> {
    let mut bytes = prefix.as_bytes().to_vec();
    while let Some(&last) = bytes.last() {
        if last < u8::MAX {
            let len = bytes.len();
            bytes[len - 1] = last + 1;
            return Some(bytes);
        }
        bytes.pop();
    }
    None
}

fn load_hindi_prefs(path: Option<&Path>) -> HashMap<String, String, RandomState> {
    let mut map = HashMap::with_hasher(RandomState::new());
    let Some(bytes) = path.and_then(|p| std::fs::read(p).ok()) else {
        return map;
    };
    let Ok(serde_json::Value::Object(obj)) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return map;
    };
    for (k, v) in obj.iter().take(MAX_HINDI_IMPORT_ENTRIES) {
        if let Some(word) = v.as_str() {
            let clean_k = sanitize_ascii_key(k);
            let clean_w = word.trim();
            if !clean_k.is_empty() && !clean_w.is_empty() {
                map.insert(clean_k, clean_w.to_string());
            }
        }
    }
    map
}

fn convert_hinglish_beams(input: &str) -> Vec<(String, u16)> {
    let chars: Vec<char> = input.chars().collect();
    let mut beams = vec![PhoneticBeam {
        text: String::with_capacity(input.len() * 3),
        prev: PrevKind::Start,
        cost: 0,
    }];

    let mut pos = 0usize;
    while pos < chars.len() {
        let rest: String = chars[pos..].iter().collect();
        let (step_len, transitions) = match_next_phonetic_unit(&rest, chars[pos]);

        let mut next_beams: Vec<PhoneticBeam> = Vec::with_capacity((beams.len() * transitions.len()).min(MAX_HINDI_BEAMS * 2));

        for beam in &beams {
            for tr in &transitions {
                let mut text = beam.text.clone();
                let new_prev = apply_transition(&mut text, beam.prev, tr);
                next_beams.push(PhoneticBeam {
                    text,
                    prev: new_prev,
                    cost: beam.cost.saturating_add(tr.cost),
                });
            }
        }

        // Deduplicate identical (text, prev) keeping lowest cost, then prune to MAX_HINDI_BEAMS.
        next_beams.sort_by(|a, b| a.cost.cmp(&b.cost).then_with(|| a.text.cmp(&b.text)));
        let mut kept: Vec<PhoneticBeam> = Vec::with_capacity(MAX_HINDI_BEAMS);
        let mut seen: HashSet<(String, u8)> = HashSet::with_capacity(MAX_HINDI_BEAMS * 2);
        for b in next_beams {
            let tag = match b.prev {
                PrevKind::Start => 0,
                PrevKind::Consonant => 1,
                PrevKind::VowelOrMark => 2,
                PrevKind::Other => 3,
            };
            if seen.insert((b.text.clone(), tag)) {
                kept.push(b);
                if kept.len() >= MAX_HINDI_BEAMS {
                    break;
                }
            }
        }
        beams = kept;
        pos += step_len;
    }

    let mut out: Vec<(String, u16)> = Vec::with_capacity(beams.len());
    let mut seen_words: HashSet<String> = HashSet::with_capacity(beams.len());
    for b in beams {
        if !b.text.is_empty() && seen_words.insert(b.text.clone()) {
            out.push((b.text, b.cost));
        }
    }
    out
}

#[derive(Clone, Copy)]
enum UnitOutput {
    Vowel {
        independent: &'static str,
        matra: &'static str, // "" for inherent 'a'
    },
    Consonant {
        glyph: &'static str,
    },
    Sign {
        glyph: &'static str,
    },
    LiteralChar(char),
}

#[derive(Clone, Copy)]
struct Transition {
    output: UnitOutput,
    cost: u16,
}

fn apply_transition(text: &mut String, prev: PrevKind, tr: &Transition) -> PrevKind {
    match tr.output {
        UnitOutput::Vowel { independent, matra } => {
            if prev == PrevKind::Consonant {
                if !matra.is_empty() {
                    text.push_str(matra);
                }
            } else {
                text.push_str(independent);
            }
            PrevKind::VowelOrMark
        }
        UnitOutput::Consonant { glyph } => {
            if prev == PrevKind::Consonant {
                text.push('्');
            }
            text.push_str(glyph);
            PrevKind::Consonant
        }
        UnitOutput::Sign { glyph } => {
            text.push_str(glyph);
            PrevKind::VowelOrMark
        }
        UnitOutput::LiteralChar(ch) => {
            text.push(ch);
            PrevKind::Other
        }
    }
}

fn match_next_phonetic_unit(rest: &str, ch0: char) -> (usize, Vec<Transition>) {
    // Multi-character matches ordered longest first (case-sensitive where Hinglish capital conventions differ).
    let rules: &[(&str, &[(UnitOutput, u16)])] = &[
        // 3-char clusters
        ("chh", &[(UnitOutput::Consonant { glyph: "छ" }, 0), (UnitOutput::Consonant { glyph: "च्छ" }, 2)]),
        ("ksh", &[(UnitOutput::Consonant { glyph: "क्ष" }, 0)]),
        ("shr", &[(UnitOutput::Consonant { glyph: "श्र" }, 0)]),
        ("rri", &[(UnitOutput::Vowel { independent: "ऋ", matra: "ृ" }, 0)]),
        ("shh", &[(UnitOutput::Consonant { glyph: "ष" }, 0)]),
        ("gya", &[
            (UnitOutput::Consonant { glyph: "ज्ञ" }, 1),
        ]),
        // 2-char clusters & vowels
        ("aa", &[(UnitOutput::Vowel { independent: "आ", matra: "ा" }, 0)]),
        ("ee", &[
            (UnitOutput::Vowel { independent: "ई", matra: "ी" }, 0),
            (UnitOutput::Vowel { independent: "इ", matra: "ि" }, 2),
        ]),
        ("ii", &[
            (UnitOutput::Vowel { independent: "ई", matra: "ी" }, 0),
            (UnitOutput::Vowel { independent: "इ", matra: "ि" }, 2),
        ]),
        ("oo", &[
            (UnitOutput::Vowel { independent: "ऊ", matra: "ू" }, 0),
            (UnitOutput::Vowel { independent: "उ", matra: "ु" }, 2),
        ]),
        ("uu", &[
            (UnitOutput::Vowel { independent: "ऊ", matra: "ू" }, 0),
            (UnitOutput::Vowel { independent: "उ", matra: "ु" }, 2),
        ]),
        ("ai", &[
            (UnitOutput::Vowel { independent: "ऐ", matra: "ै" }, 0),
            (UnitOutput::Vowel { independent: "अइ", matra: "इ" }, 4),
        ]),
        ("au", &[(UnitOutput::Vowel { independent: "औ", matra: "ौ" }, 0)]),
        ("ou", &[(UnitOutput::Vowel { independent: "औ", matra: "ौ" }, 0)]),
        ("ri", &[(UnitOutput::Vowel { independent: "ऋ", matra: "ृ" }, 1)]),
        ("aN", &[(UnitOutput::Sign { glyph: "ँ" }, 0)]),
        ("ah", &[(UnitOutput::Sign { glyph: "ः" }, 1)]),
        ("kh", &[(UnitOutput::Consonant { glyph: "ख" }, 0)]),
        ("gh", &[(UnitOutput::Consonant { glyph: "घ" }, 0)]),
        ("ng", &[
            (UnitOutput::Sign { glyph: "ंग" }, 0),
            (UnitOutput::Consonant { glyph: "ङ्ग" }, 2),
        ]),
        ("ch", &[(UnitOutput::Consonant { glyph: "च" }, 0), (UnitOutput::Consonant { glyph: "छ" }, 3)]),
        ("Ch", &[(UnitOutput::Consonant { glyph: "छ" }, 0)]),
        ("jh", &[(UnitOutput::Consonant { glyph: "झ" }, 0)]),
        ("Th", &[(UnitOutput::Consonant { glyph: "ठ" }, 0)]),
        ("Dh", &[(UnitOutput::Consonant { glyph: "ढ" }, 0)]),
        ("th", &[
            (UnitOutput::Consonant { glyph: "थ" }, 0),
            (UnitOutput::Consonant { glyph: "ठ" }, 2),
        ]),
        ("dh", &[
            (UnitOutput::Consonant { glyph: "ध" }, 0),
            (UnitOutput::Consonant { glyph: "ढ" }, 2),
        ]),
        ("ph", &[
            (UnitOutput::Consonant { glyph: "फ" }, 0),
            (UnitOutput::Consonant { glyph: "फ़" }, 2),
        ]),
        ("bh", &[(UnitOutput::Consonant { glyph: "भ" }, 0)]),
        ("sh", &[(UnitOutput::Consonant { glyph: "श" }, 0), (UnitOutput::Consonant { glyph: "ष" }, 2)]),
        ("Sh", &[(UnitOutput::Consonant { glyph: "ष" }, 0)]),
        ("tr", &[(UnitOutput::Consonant { glyph: "त्र" }, 0)]),
        ("gy", &[(UnitOutput::Consonant { glyph: "ज्ञ" }, 0)]),
        ("jn", &[(UnitOutput::Consonant { glyph: "ज्ञ" }, 1)]),
        ("x", &[(UnitOutput::Consonant { glyph: "क्ष" }, 0)]),
    ];

    for &(prefix, alts) in rules {
        if rest.starts_with(prefix) {
            let transitions = alts
                .iter()
                .map(|&(output, cost)| Transition { output, cost })
                .collect();
            return (prefix.chars().count(), transitions);
        }
    }

    // 1-char exact match
    let single = match ch0 {
        'a' => vec![
            Transition { output: UnitOutput::Vowel { independent: "अ", matra: "" }, cost: 0 },
            Transition { output: UnitOutput::Vowel { independent: "आ", matra: "ा" }, cost: 1 },
        ],
        'A' => vec![
            Transition { output: UnitOutput::Vowel { independent: "आ", matra: "ा" }, cost: 0 },
        ],
        'i' => vec![
            Transition { output: UnitOutput::Vowel { independent: "इ", matra: "ि" }, cost: 0 },
            Transition { output: UnitOutput::Vowel { independent: "ई", matra: "ी" }, cost: 1 },
        ],
        'I' => vec![
            Transition { output: UnitOutput::Vowel { independent: "ई", matra: "ी" }, cost: 0 },
        ],
        'u' => vec![
            Transition { output: UnitOutput::Vowel { independent: "उ", matra: "ु" }, cost: 0 },
            Transition { output: UnitOutput::Vowel { independent: "ऊ", matra: "ू" }, cost: 1 },
        ],
        'U' => vec![
            Transition { output: UnitOutput::Vowel { independent: "ऊ", matra: "ू" }, cost: 0 },
        ],
        'e' => vec![
            Transition { output: UnitOutput::Vowel { independent: "ए", matra: "े" }, cost: 0 },
        ],
        'E' => vec![
            Transition { output: UnitOutput::Vowel { independent: "ऐ", matra: "ै" }, cost: 0 },
        ],
        'o' => vec![
            Transition { output: UnitOutput::Vowel { independent: "ओ", matra: "ो" }, cost: 0 },
        ],
        'O' => vec![
            Transition { output: UnitOutput::Vowel { independent: "औ", matra: "ौ" }, cost: 0 },
        ],
        'k' | 'K' => vec![Transition { output: UnitOutput::Consonant { glyph: "क" }, cost: 0 }],
        'q' | 'Q' => vec![Transition { output: UnitOutput::Consonant { glyph: "क़" }, cost: 0 }],
        'g' | 'G' => vec![Transition { output: UnitOutput::Consonant { glyph: "ग" }, cost: 0 }],
        'c' | 'C' => vec![Transition { output: UnitOutput::Consonant { glyph: "च" }, cost: 0 }],
        'j' | 'J' => vec![Transition { output: UnitOutput::Consonant { glyph: "ज" }, cost: 0 }],
        'z' | 'Z' => vec![Transition { output: UnitOutput::Consonant { glyph: "ज़" }, cost: 0 }],
        't' => vec![
            Transition { output: UnitOutput::Consonant { glyph: "त" }, cost: 0 },
            Transition { output: UnitOutput::Consonant { glyph: "ट" }, cost: 1 },
        ],
        'T' => vec![Transition { output: UnitOutput::Consonant { glyph: "ट" }, cost: 0 }],
        'd' => vec![
            Transition { output: UnitOutput::Consonant { glyph: "द" }, cost: 0 },
            Transition { output: UnitOutput::Consonant { glyph: "ड" }, cost: 1 },
        ],
        'D' => vec![Transition { output: UnitOutput::Consonant { glyph: "ड" }, cost: 0 }],
        'n' => vec![
            Transition { output: UnitOutput::Consonant { glyph: "न" }, cost: 0 },
            Transition { output: UnitOutput::Sign { glyph: "ं" }, cost: 1 },
            Transition { output: UnitOutput::Consonant { glyph: "ण" }, cost: 3 },
        ],
        'N' => vec![
            Transition { output: UnitOutput::Sign { glyph: "ँ" }, cost: 0 },
            Transition { output: UnitOutput::Consonant { glyph: "ण" }, cost: 1 },
            Transition { output: UnitOutput::Sign { glyph: "ं" }, cost: 2 },
        ],
        'p' | 'P' => vec![Transition { output: UnitOutput::Consonant { glyph: "प" }, cost: 0 }],
        'f' | 'F' => vec![
            Transition { output: UnitOutput::Consonant { glyph: "फ" }, cost: 0 },
            Transition { output: UnitOutput::Consonant { glyph: "फ़" }, cost: 1 },
        ],
        'b' | 'B' => vec![Transition { output: UnitOutput::Consonant { glyph: "ब" }, cost: 0 }],
        'm' | 'M' => vec![
            Transition { output: UnitOutput::Consonant { glyph: "म" }, cost: 0 },
            Transition { output: UnitOutput::Sign { glyph: "ं" }, cost: 1 },
        ],
        'y' | 'Y' => vec![Transition { output: UnitOutput::Consonant { glyph: "य" }, cost: 0 }],
        'r' | 'R' => vec![Transition { output: UnitOutput::Consonant { glyph: "र" }, cost: 0 }],
        'l' | 'L' => vec![Transition { output: UnitOutput::Consonant { glyph: "ल" }, cost: 0 }],
        'v' | 'V' | 'w' | 'W' => vec![Transition { output: UnitOutput::Consonant { glyph: "व" }, cost: 0 }],
        's' | 'S' => vec![Transition { output: UnitOutput::Consonant { glyph: "स" }, cost: 0 }],
        'h' => vec![Transition { output: UnitOutput::Consonant { glyph: "ह" }, cost: 0 }],
        'H' => vec![Transition { output: UnitOutput::Sign { glyph: "ः" }, cost: 0 }],
        '0'..='9' => {
            let dev = char::from_u32(0x0966 + (ch0 as u32 - '0' as u32)).unwrap_or(ch0);
            vec![Transition { output: UnitOutput::LiteralChar(dev), cost: 0 }]
        }
        '.' => vec![
            Transition { output: UnitOutput::LiteralChar('।'), cost: 0 },
            Transition { output: UnitOutput::LiteralChar('.'), cost: 2 },
        ],
        _ => vec![Transition { output: UnitOutput::LiteralChar(ch0), cost: 0 }],
    };

    (1, single)
}

fn is_common_hindi_word(word: &str) -> bool {
    COMMON_HINDI_WORDS.contains(&word)
}

const HINGLISH_EXACT_WORDS: &[(&str, &[&str])] = &[
    ("namaste", &["नमस्ते"]),
    ("namaskar", &["नमस्कार"]),
    ("dhanyavaad", &["धन्यवाद"]),
    ("dhanyawad", &["धन्यवाद"]),
    ("shukriya", &["शुक्रिया"]),
    ("bharat", &["भारत"]),
    ("hindustan", &["हिन्दुस्तान"]),
    ("hindi", &["हिन्दी", "हिंदी"]),
    ("kaise", &["कैसे", "कैसी"]),
    ("kaisi", &["कैसी"]),
    ("kaisa", &["कैसा"]),
    ("kya", &["क्या"]),
    ("kyon", &["क्यों"]),
    ("kyun", &["क्यूँ", "क्यों"]),
    ("kyunki", &["क्योंकि"]),
    ("aap", &["आप"]),
    ("aapka", &["आपका"]),
    ("aapki", &["आपकी"]),
    ("aapke", &["आपके"]),
    ("main", &["मैं", "में"]),
    ("mein", &["में", "मैं"]),
    ("hum", &["हम"]),
    ("tum", &["तुम"]),
    ("mera", &["मेरा"]),
    ("meri", &["मेरी"]),
    ("mere", &["मेरे"]),
    ("tera", &["तेरा"]),
    ("hamara", &["हमारा"]),
    ("humara", &["हमारा"]),
    ("hai", &["है", "हैं"]),
    ("hain", &["हैं"]),
    ("hoon", &["हूँ"]),
    ("hun", &["हूँ"]),
    ("ho", &["हो"]),
    ("tha", &["था"]),
    ("thi", &["थी"]),
    ("the", &["थे"]),
    ("achha", &["अच्छा", "अच्छे", "अच्छी"]),
    ("accha", &["अच्छा"]),
    ("achhe", &["अच्छे"]),
    ("theek", &["ठीक"]),
    ("thik", &["ठीक"]),
    ("bahut", &["बहुत"]),
    ("bohot", &["बहुत"]),
    ("nahi", &["नहीं"]),
    ("nahin", &["नहीं"]),
    ("haan", &["हाँ"]),
    ("han", &["हाँ"]),
    ("ji", &["जी"]),
    ("kahan", &["कहाँ"]),
    ("yahan", &["यहाँ"]),
    ("wahan", &["वहाँ"]),
    ("kaun", &["कौन"]),
    ("kab", &["कब"]),
    ("kitna", &["कितना"]),
    ("abhi", &["अभी"]),
    ("aaj", &["आज"]),
    ("kal", &["कल"]),
    ("parso", &["परसों"]),
    ("subah", &["सुबह"]),
    ("shaam", &["शाम"]),
    ("raat", &["रात"]),
    ("din", &["दिन"]),
    ("samay", &["समय"]),
    ("waqt", &["वक़्त", "वक्त"]),
    ("dost", &["दोस्त"]),
    ("bhai", &["भाई"]),
    ("behen", &["बहन"]),
    ("maa", &["माँ"]),
    ("pita", &["पिता"]),
    ("ghar", &["घर"]),
    ("kaam", &["काम"]),
    ("baat", &["बात"]),
    ("paani", &["पानी"]),
    ("pani", &["पानी"]),
    ("khana", &["खाना"]),
    ("pyaar", &["प्यार"]),
    ("pyar", &["प्यार"]),
    ("dil", &["दिल"]),
    ("zindagi", &["ज़िन्दगी", "जिंदगी"]),
    ("duniya", &["दुनिया"]),
    ("desh", &["देश"]),
    ("shahar", &["शहर"]),
    ("gaon", &["गाँव"]),
    ("log", &["लोग"]),
    ("sab", &["सब"]),
    ("kuch", &["कुछ"]),
    ("kuchh", &["कुछ"]),
    ("aur", &["और"]),
    ("lekin", &["लेकिन"]),
    ("par", &["पर"]),
    ("agar", &["अगर"]),
    ("phir", &["फिर"]),
    ("bhi", &["भी"]),
    ("sirf", &["सिर्फ़", "सिर्फ"]),
    ("woh", &["वह", "वो"]),
    ("yeh", &["यह", "ये"]),
    ("iska", &["इसका"]),
    ("uska", &["उसका"]),
    ("unke", &["उनके"]),
    ("karna", &["करना"]),
    ("karo", &["करो"]),
    ("kijiye", &["कीजिए"]),
    ("boli", &["बोली"]),
    ("bolo", &["बोलो"]),
    ("batao", &["बताओ"]),
    ("bataiye", &["बताइए"]),
    ("samajh", &["समझ"]),
    ("dekh", &["देख"]),
    ("dekho", &["देखो"]),
    ("suno", &["सुनो"]),
    ("aao", &["आओ"]),
    ("jao", &["जाओ"]),
    ("chalo", &["चलो"]),
    ("ruko", &["रुको"]),
    ("milte", &["मिलते"]),
    ("khush", &["ख़ुश", "खुश"]),
    ("sundar", &["सुन्दर", "सुंदर"]),
    ("naya", &["नया"]),
    ("purana", &["पुराना"]),
    ("bada", &["बड़ा"]),
    ("chhota", &["छोटा"]),
    ("zaroor", &["ज़रूर", "जरूर"]),
    ("bilkul", &["बिल्कुल"]),
    ("shayad", &["शायद"]),
    ("swagat", &["स्वागत"]),
    ("pranam", &["प्रणाम"]),
    ("shubh", &["शुभ"]),
    ("prem", &["प्रेम"]),
    ("shanti", &["शांति"]),
    ("gyan", &["ज्ञान"]),
];

const COMMON_HINDI_WORDS: &[&str] = &[
    "नमस्ते", "नमस्कार", "धन्यवाद", "शुक्रिया", "भारत", "हिन्दी", "हिंदी",
    "कैसे", "कैसी", "कैसा", "क्या", "क्यों", "क्यूँ", "क्योंकि", "आप", "आपका", "आपकी",
    "आपके", "मैं", "में", "हम", "तुम", "मेरा", "मेरी", "मेरे", "तेरा", "हमारा",
    "है", "हैं", "हूँ", "हो", "था", "थी", "थे", "अच्छा", "अच्छे", "अच्छी", "ठीक",
    "बहुत", "नहीं", "हाँ", "जी", "कहाँ", "यहाँ", "वहाँ", "कौन", "कब", "कितना",
    "अभी", "आज", "कल", "परसों", "सुबह", "शाम", "रात", "दिन", "समय", "वक्त",
    "दोस्त", "भाई", "बहन", "माँ", "पिता", "घर", "काम", "बात", "पानी", "खाना",
    "प्यार", "दिल", "ज़िन्दगी", "दुनिया", "देश", "शहर", "गाँव", "लोग", "सब", "कुछ",
    "और", "लेकिन", "पर", "अगर", "फिर", "भी", "सिर्फ़", "सिर्फ", "वह", "यह", "वो", "ये",
    "इसका", "उसका", "उनके", "करना", "करो", "कीजिए", "बोलो", "बताओ", "बताइए", "समझ",
    "देखो", "सुनो", "आओ", "जाओ", "चलो", "रुको", "मिलते", "ख़ुश", "खुश", "सुन्दर",
    "सुंदर", "नया", "पुराना", "बड़ा", "छोटा", "ज़रूर", "जरूर", "बिल्कुल", "शायद", "स्वागत",
    "प्रणाम", "शुभ", "प्रेम", "शांति", "ज्ञान", "नाम", "पता", "खबर", "मदद", "सवाल",
    "जवाब", "किताब", "स्कूल", "कहानी", "गाना", "फूल", "सपना", "रास्ता", "आशा", "खुशी",
    "जीवन", "मन", "हाथ", "आँख", "बच्चा", "बच्चे", "परिवार", "माता", "मित्र", "सही", "गलत",
    "जल्दी", "धीरे", "ऊपर", "नीचे", "अंदर", "बाहर", "पास", "दूर", "साथ", "बिना", "लिए",
    "सकता", "सकते", "चाहिए", "रहा", "रही", "रहे", "गया", "गई", "गए", "किया", "दिया", "लिया",
    "आया", "आए", "हुआ", "हुई", "हुए", "होगा", "होगी", "होंगे", "करता", "करते", "करती",
    "सोच", "पढ़ना", "लिखना", "खेलना", "चलना", "रुकना", "मिलना", "सीखना", "समझाना",
    "भाषा", "शब्द", "वाक्य", "अक्षर", "आवाज़", "फोन", "संदेश", "तस्वीर", "वीडियो",
    "सरकार", "समाज", "इतिहास", "विज्ञान", "प्रकृति", "सूरज", "चाँद", "तारे", "आसमान",
    "ज़मीन", "हवा", "आग", "नदी", "पहाड़", "जंगल", "बारिश", "सर्दी", "गर्मी", "चाय",
    "कॉफी", "रोटी", "चावल", "दाल", "सब्ज़ी", "फल", "मिठाई", "नमक", "चीनी", "दूध",
];
