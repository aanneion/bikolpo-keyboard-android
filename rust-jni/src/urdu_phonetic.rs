use std::collections::{HashMap, HashSet};
use std::hash::RandomState;
use std::path::{Path, PathBuf};

use fst::{IntoStreamer, Map, Streamer};

const URDU_PREFS_FILE_NAME: &str = "urdu_typing_prefs.json";
const MAX_URDU_SUGGESTIONS: usize = 6;
const MAX_URDU_PREFIX_SCAN: usize = 256;
const MAX_URDU_IMPORT_ENTRIES: usize = 50_000;

static URDU_ROMAN_FST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/urdu_roman.fst"));

pub struct UrduPhoneticEngine {
    fst: Map<&'static [u8]>,
    selections: HashMap<String, String, RandomState>,
    prefs_path: Option<PathBuf>,
}

impl UrduPhoneticEngine {
    pub fn new(data_dir: Option<&Path>) -> Self {
        let fst = Map::new(URDU_ROMAN_FST).expect("valid embedded urdu_roman.fst");
        let prefs_path = data_dir.map(|d| d.join(URDU_PREFS_FILE_NAME));
        let selections = load_urdu_prefs(prefs_path.as_deref());
        Self {
            fst,
            selections,
            prefs_path,
        }
    }

    pub fn reload_from_disk(&mut self) {
        self.selections = load_urdu_prefs(self.prefs_path.as_deref());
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
                return Err("Invalid Urdu selections section".to_string());
            };
            for (k, raw) in obj.iter().take(MAX_URDU_IMPORT_ENTRIES) {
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

        // Step 1a: Learned user preferences
        if let Some(pref) = self.selections.get(&lookup_key) {
            scored.push((10_000_000, pref.clone()));
        } else if !roman_lower.is_empty()
            && let Some(pref) = self.selections.get(&roman_lower)
        {
            scored.push((9_500_000, pref.clone()));
        }

        // Step 1b: Exact FST matches (<roman_lower>\t<urdu_word>)
        let mut exact_count = 0usize;
        if !roman_lower.is_empty() {
            let mut exact_start = Vec::with_capacity(roman_lower.len() + 1);
            exact_start.extend_from_slice(roman_lower.as_bytes());
            exact_start.push(b'\t');

            let mut exact_end = Vec::with_capacity(roman_lower.len() + 1);
            exact_end.extend_from_slice(roman_lower.as_bytes());
            exact_end.push(b'\n'); // 0x0A immediately follows '\t' (0x09)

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

        // Step 2: Prefix completions for inputs >= 3 chars when exact hits < 5
        if roman_lower.len() >= 3
            && exact_count < 5
            && let Some(upper) = ascii_prefix_upper_bound(&roman_lower)
        {
            let mut stream = self.fst.range().ge(roman_lower.as_bytes()).lt(&upper).into_stream();
            let mut scanned = 0usize;
            while let Some((key_bytes, fst_score)) = stream.next() {
                scanned += 1;
                if scanned > MAX_URDU_PREFIX_SCAN {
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

        // Step 3: Rule-based Roman -> Urdu OOV transliterator fallback (names, places, rare words)
        if exact_count < 3 {
            let fallback_base = if roman_lower.is_empty() {
                trimmed
            } else {
                &roman_lower
            };
            for (idx, word) in transliterate_roman_urdu_oov(fallback_base)
                .into_iter()
                .enumerate()
            {
                let score = 1_000 - (idx as i64 * 20);
                scored.push((score, word));
            }
        }

        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        let mut seen: HashSet<String> = HashSet::with_capacity(MAX_URDU_SUGGESTIONS * 2);
        let mut out = Vec::with_capacity(MAX_URDU_SUGGESTIONS);
        for (_, word) in scored {
            if !word.is_empty() && seen.insert(word.clone()) {
                out.push(word);
                if out.len() >= MAX_URDU_SUGGESTIONS {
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

fn load_urdu_prefs(path: Option<&Path>) -> HashMap<String, String, RandomState> {
    let mut map = HashMap::with_hasher(RandomState::new());
    let Some(bytes) = path.and_then(|p| std::fs::read(p).ok()) else {
        return map;
    };
    let Ok(serde_json::Value::Object(obj)) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return map;
    };
    for (k, v) in obj.iter().take(MAX_URDU_IMPORT_ENTRIES) {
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

/// Lightweight rule-based Roman -> Urdu fallback transliterator for OOV names and places
/// (e.g., "dhaka" -> "ڈھاکہ", "karachi" -> "کراچی", "lahore" -> "لاہور", "sajjad" -> "سجاد").
fn transliterate_roman_urdu_oov(input: &str) -> Vec<String> {
    let lower = input.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return Vec::new();
    }

    // Handle digits directly in Urdu script when user enters numbers
    if lower.chars().all(|c| c.is_ascii_digit()) {
        let digits: String = lower
            .chars()
            .map(|c| char::from_u32(0x06F0 + (c as u32 - '0' as u32)).unwrap_or(c))
            .collect();
        return vec![digits];
    }

    let bytes = lower.as_bytes();
    let mut primary = String::with_capacity(bytes.len() * 2);
    let mut secondary = String::with_capacity(bytes.len() * 2);
    let mut i = 0usize;

    while i < bytes.len() {
        let is_start = i == 0;
        let rem = &lower[i..];

        // 2-char consonant clusters & long vowels
        if rem.starts_with("kh") {
            primary.push('خ');
            secondary.push_str("کھ");
            i += 2;
            continue;
        }
        if rem.starts_with("gh") {
            primary.push('غ');
            secondary.push_str("گھ");
            i += 2;
            continue;
        }
        if rem.starts_with("sh") {
            primary.push('ش');
            secondary.push('ش');
            i += 2;
            continue;
        }
        if rem.starts_with("ch") {
            primary.push('چ');
            secondary.push('چ');
            i += 2;
            continue;
        }
        if rem.starts_with("bh") {
            primary.push_str("بھ");
            secondary.push_str("بھ");
            i += 2;
            continue;
        }
        if rem.starts_with("ph") {
            primary.push_str("پھ");
            secondary.push('ف');
            i += 2;
            continue;
        }
        if rem.starts_with("th") {
            primary.push_str("تھ");
            secondary.push_str("ٹھ");
            i += 2;
            continue;
        }
        if rem.starts_with("dh") {
            primary.push_str("ڈھ");
            secondary.push_str("دھ");
            i += 2;
            continue;
        }
        if rem.starts_with("jh") {
            primary.push_str("جھ");
            secondary.push_str("جھ");
            i += 2;
            continue;
        }
        if rem.starts_with("aa") {
            let g = if is_start { 'آ' } else { 'ا' };
            primary.push(g);
            secondary.push(g);
            i += 2;
            continue;
        }
        if rem.starts_with("ee") || rem.starts_with("ii") || rem.starts_with("ai") || rem.starts_with("ey") {
            if is_start {
                primary.push_str("ای");
                secondary.push_str("ای");
            } else if i + 2 == bytes.len() && rem.starts_with("ai") {
                primary.push('ے');
                secondary.push('ی');
            } else {
                primary.push('ی');
                secondary.push('ی');
            }
            i += 2;
            continue;
        }
        if rem.starts_with("oo") || rem.starts_with("uu") || rem.starts_with("ou") || rem.starts_with("au") {
            if is_start {
                primary.push_str("او");
                secondary.push_str("او");
            } else {
                primary.push('و');
                secondary.push('و');
            }
            i += 2;
            continue;
        }

        let b = bytes[i];
        let is_end = i + 1 == bytes.len();
        // Collapse geminate consonants (e.g., "sajjad" -> "سجاد", "abbas" -> "عباس")
        let is_consonant = matches!(
            b,
            b'b' | b'c' | b'd' | b'f' | b'g' | b'h' | b'j' | b'k' | b'l' | b'm'
                | b'n' | b'p' | b'q' | b'r' | b's' | b't' | b'v' | b'w' | b'x' | b'z'
        );
        if is_consonant && i + 1 < bytes.len() && bytes[i + 1] == b {
            i += 1;
        }

        match b {
            b'a' => {
                if is_start {
                    primary.push('ا');
                    secondary.push('آ');
                } else if is_end {
                    primary.push('ہ');
                    secondary.push('ا');
                } else {
                    // Short medial 'a' is usually unwritten in Urdu (e.g. "karachi" keeps 'a' only where long;
                    // keep 'ا' in open syllables before single consonant or omit in secondary).
                    let next_is_vowel = i + 1 < bytes.len() && matches!(bytes[i + 1], b'a' | b'e' | b'i' | b'o' | b'u');
                    if !next_is_vowel {
                        primary.push('ا');
                    }
                }
            }
            b'e' => {
                if is_start {
                    primary.push_str("ای");
                    secondary.push('ا');
                } else if is_end {
                    // Silent final 'e' (like "lahore") vs vowel 'ے'
                    secondary.push('ے');
                } else {
                    primary.push('ی');
                    secondary.push('ے');
                }
            }
            b'i' => {
                if is_start {
                    primary.push('ا');
                    secondary.push_str("ای");
                } else {
                    primary.push('ی');
                    if !is_end {
                        // Medial short 'i' often unwritten (e.g. "mirpur" -> میرپور vs "pakistan")
                    }
                }
            }
            b'o' => {
                if is_start {
                    primary.push_str("او");
                    secondary.push('ا');
                } else {
                    primary.push('و');
                    secondary.push('و');
                }
            }
            b'u' => {
                if is_start {
                    primary.push('ا');
                    secondary.push_str("او");
                } else {
                    primary.push('و');
                    secondary.push('و');
                }
            }
            b'b' => { primary.push('ب'); secondary.push('ب'); }
            b'c' => { primary.push('ک'); secondary.push('س'); }
            b'd' => { primary.push('د'); secondary.push('ڈ'); }
            b'f' => { primary.push('ف'); secondary.push('ف'); }
            b'g' => { primary.push('گ'); secondary.push('غ'); }
            b'h' => { primary.push('ہ'); secondary.push('ح'); }
            b'j' => { primary.push('ج'); secondary.push('ج'); }
            b'k' => { primary.push('ک'); secondary.push('ق'); }
            b'l' => { primary.push('ل'); secondary.push('ل'); }
            b'm' => { primary.push('م'); secondary.push('م'); }
            b'n' => {
                if is_end && i > 0 && matches!(bytes[i - 1], b'a' | b'e' | b'i' | b'o' | b'u') {
                    primary.push('ن');
                    secondary.push('ں');
                } else {
                    primary.push('ن');
                    secondary.push('ن');
                }
            }
            b'p' => { primary.push('پ'); secondary.push('پ'); }
            b'q' => { primary.push('ق'); secondary.push('ق'); }
            b'r' => { primary.push('ر'); secondary.push('ڑ'); }
            b's' => { primary.push('س'); secondary.push('ص'); }
            b't' => { primary.push('ت'); secondary.push('ٹ'); }
            b'v' | b'w' => { primary.push('و'); secondary.push('و'); }
            b'x' => { primary.push_str("کس"); secondary.push_str("کس"); }
            b'y' => { primary.push('ی'); secondary.push('ے'); }
            b'z' => { primary.push('ز'); secondary.push('ذ'); }
            b'0'..=b'9' => {
                let d = char::from_u32(0x06F0 + (b - b'0') as u32).unwrap_or(b as char);
                primary.push(d);
                secondary.push(d);
            }
            _ => {}
        }
        i += 1;
    }

    let mut out = Vec::new();
    if !primary.is_empty() {
        out.push(primary.clone());
    }
    if !secondary.is_empty() && secondary != primary {
        out.push(secondary);
    }
    out
}
