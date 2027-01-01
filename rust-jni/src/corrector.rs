//! Fast native phonetic & context-aware word correction for Voice Canvas Pick-to-Fix.

use std::collections::{HashMap, HashSet, VecDeque};

use ahash::RandomState;
use edit_distance::edit_distance;
use fst::raw::Fst;
use fst::Streamer;

use crate::english_words::{
    is_common_english_word, EN_CONTRACTION_FIXES, EN_HOMOPHONE_GROUPS, EN_TYPO_FIXES,
};
use crate::phonetic_skeleton::{
    coarse_bangla_key, normalize_bangla, strict_bangla_key,
};
use crate::typing::{
    decode_bangla_bytes, encode_bangla_prefix, is_common_bangla_word, is_numeric_token,
    morphological_penalty, strip_outer_word_punctuation, NextWordEntry,
};

const BANGLA_PHONETIC_FST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bangla_phonetic.fst"));
const ENGLISH_WORDS_FST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/english_words.fst"));
const MAX_CORRECTIONS: usize = 9;
const MAX_EN_TYPING_SUGGESTIONS: usize = 5;
const MAX_EXACT_PHONETIC_HITS: usize = 64;
const MAX_NEAR_PHONETIC_HITS: usize = 30;
const MAX_ROOT_COMPLETIONS: usize = 16;

pub(crate) struct WordCorrector {
    phonetic_fst: Fst<&'static [u8]>,
    en_words: Vec<String>,
    en_phonetic_buckets: HashMap<String, Vec<String>, RandomState>,
}

impl WordCorrector {
    pub(crate) fn new() -> Self {
        let phonetic_fst =
            Fst::new(BANGLA_PHONETIC_FST).expect("valid embedded bangla_phonetic.fst");
        let en_fst =
            Fst::new(ENGLISH_WORDS_FST).expect("valid embedded english_words.fst");
        let mut en_words = Vec::with_capacity(9_000);
        let mut en_phonetic_buckets: HashMap<String, Vec<String>, RandomState> =
            HashMap::with_capacity_and_hasher(6_000, RandomState::new());

        let mut stream = en_fst.stream();
        while let Some((key, _)) = stream.next() {
            if let Ok(word) = std::str::from_utf8(key)
                && !word.is_empty()
            {
                let phon = english_phonetic_key(word);
                let owned = word.to_string();
                if !phon.is_empty() {
                    en_phonetic_buckets
                        .entry(phon)
                        .or_default()
                        .push(owned.clone());
                }
                en_words.push(owned);
            }
        }

        Self {
            phonetic_fst,
            en_words,
            en_phonetic_buckets,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn correct_word(
        &self,
        raw_word: &str,
        words_fst: &Fst<&'static [u8]>,
        learned_corrections: Option<&Vec<NextWordEntry>>,
        context_scores: &HashMap<String, u32, RandomState>,
        learned_bn_vocab: &[String],
        learned_en_vocab: &[String],
        learned_script_vocab: &[String],
    ) -> Vec<String> {
        let clean = strip_outer_word_punctuation(raw_word);
        if clean.is_empty() || is_numeric_token(clean) {
            return Vec::new();
        }

        let has_bengali = clean.chars().any(is_bengali_char);
        if has_bengali {
            return self.correct_bangla(
                clean,
                words_fst,
                learned_corrections,
                context_scores,
                learned_bn_vocab,
            );
        }

        if clean.chars().any(|c| c.is_ascii_alphabetic()) {
            return self.correct_english(
                clean,
                learned_corrections,
                context_scores,
                learned_en_vocab,
            );
        }

        self.correct_learned_script_word(
            clean,
            learned_corrections,
            context_scores,
            learned_script_vocab,
        )
    }

    pub(crate) fn suggest_english(
        &self,
        current_word: &str,
        context_scores: &HashMap<String, u32, RandomState>,
        learned_en_vocab: &[String],
    ) -> Vec<String> {
        let trimmed = strip_outer_word_punctuation(current_word);
        if trimmed.is_empty() || !trimmed.chars().any(|c| c.is_ascii_alphabetic()) {
            return Vec::new();
        }

        let alpha_count = trimmed.chars().filter(|c| c.is_ascii_alphabetic()).count();
        let is_all_caps = alpha_count > 1
            && trimmed
                .chars()
                .filter(|c| c.is_ascii_alphabetic())
                .all(|c| c.is_ascii_uppercase());
        let is_title_case =
            !is_all_caps && trimmed.chars().next().is_some_and(|c| c.is_ascii_uppercase());

        let normalized_input = trimmed.replace('’', "'");
        let lower = normalized_input.to_ascii_lowercase();
        let input_len = lower.len();
        let mut pool: HashMap<String, i64, RandomState> =
            HashMap::with_capacity_and_hasher(48, RandomState::new());

        // 1. Exact & prefix matches in learned user vocabulary
        for w in learned_en_vocab {
            let lw = w.trim().replace('’', "'").to_ascii_lowercase();
            if lw.is_empty() || !lw.starts_with(&lower) {
                continue;
            }
            let exact_bonus = if lw == lower { 110_000 } else { 0 };
            let len_diff = (lw.len().saturating_sub(input_len)) as i64;
            insert_best_score(&mut pool, lw, 85_000 + exact_bonus - len_diff * 1_200);
        }

        // 2. Context-predicted English words matching prefix (4-gram context boost)
        for (w, &weight) in context_scores {
            let lw = w.trim().replace('’', "'").to_ascii_lowercase();
            if lw.is_empty() || !lw.starts_with(&lower) {
                continue;
            }
            let exact_bonus = if lw == lower { 90_000 } else { 0 };
            let len_diff = (lw.len().saturating_sub(input_len)) as i64;
            let ctx_score = 105_000 + exact_bonus + (weight as i64).min(200) * 600 - len_diff * 900;
            insert_best_score(&mut pool, lw, ctx_score);
        }

        // 3. Common contractions (exact slip prioritized #1; prefix matches also included)
        for &(slip, fixed) in EN_CONTRACTION_FIXES {
            if lower == slip || lower == fixed {
                insert_best_score(&mut pool, fixed.to_string(), 250_000);
            } else if input_len >= 2 && (slip.starts_with(&lower) || fixed.starts_with(&lower)) {
                let len_diff = (fixed.len().saturating_sub(input_len)) as i64;
                insert_best_score(&mut pool, fixed.to_string(), 62_000 - len_diff * 1_000);
            }
        }

        // 4. Instant high-frequency typo fixes
        for &(typo, fixed) in EN_TYPO_FIXES {
            if lower == typo {
                insert_best_score(&mut pool, fixed.to_string(), 240_000);
            }
        }

        // 5. O(log N) binary-search prefix completions in english_words.fst (8,490 words)
        let exact_in_dict = self.en_words.binary_search(&lower).is_ok();
        let start_idx = self.en_words.partition_point(|w| w.as_str() < lower.as_str());
        for w in self.en_words[start_idx..].iter().take(48) {
            if !w.starts_with(&lower) {
                break;
            }
            let len_diff = (w.len().saturating_sub(input_len)) as i64;
            let common_boost = if is_common_english_word(w) { 38_000 } else { 0 };
            let ctx_boost = context_scores
                .get(w)
                .map(|&wt| 25_000 + (wt as i64).min(200) * 400)
                .unwrap_or(0);
            let score = if w == &lower {
                145_000 + common_boost + ctx_boost
            } else {
                68_000 + common_boost + ctx_boost - len_diff * 1_800
            };
            insert_best_score(&mut pool, w.clone(), score);
        }

        // 6. 1-2 edit typo fixes when the typed token isn't an exact dictionary word
        if input_len >= 2 && !exact_in_dict && pool.len() < MAX_EN_TYPING_SUGGESTIONS {
            let input_phon = english_phonetic_key(&lower);
            let max_ed = if input_len <= 3 { 1 } else { 2 };
            let lower_first = lower.as_bytes().first().copied();

            if let Some(bucket_hits) = self.en_phonetic_buckets.get(&input_phon) {
                for w in bucket_hits.iter().take(24) {
                    let ed = edit_distance(w, &lower);
                    if ed <= 3 {
                        let common_boost = if is_common_english_word(w) { 20_000 } else { 0 };
                        let first_bonus = if w.as_bytes().first().copied() == lower_first {
                            3_000
                        } else {
                            0
                        };
                        insert_best_score(
                            &mut pool,
                            w.clone(),
                            58_000 + common_boost + first_bonus - (ed as i64) * 6_000,
                        );
                    }
                }
            }

            for w in &self.en_words {
                if w.len().abs_diff(input_len) > 2 {
                    continue;
                }
                let ed = edit_distance(w, &lower);
                if ed <= max_ed {
                    let phon_dist = edit_distance(&*english_phonetic_key(w), &input_phon);
                    let common_boost = if is_common_english_word(w) { 18_000 } else { 0 };
                    let first_bonus = if w.as_bytes().first().copied() == lower_first {
                        2_500
                    } else {
                        0
                    };
                    insert_best_score(
                        &mut pool,
                        w.clone(),
                        52_000 + common_boost + first_bonus
                            - (ed as i64) * 7_500
                            - (phon_dist as i64) * 2_500,
                    );
                }
            }
        }

        if pool.is_empty() {
            return Vec::new();
        }

        let mut ranked: Vec<(i64, bool, usize, String)> = pool
            .into_iter()
            .map(|(w, score)| {
                let common = is_common_english_word(&w);
                let len = w.len();
                (score, common, len, w)
            })
            .collect();

        ranked.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
        });

        let mut seen: HashSet<String, RandomState> =
            HashSet::with_capacity_and_hasher(MAX_EN_TYPING_SUGGESTIONS * 2, RandomState::new());
        let mut out = Vec::with_capacity(MAX_EN_TYPING_SUGGESTIONS);
        for (_, _, _, cand) in ranked {
            let cased = apply_english_case(&cand, is_all_caps, is_title_case);
            if seen.insert(cased.clone()) {
                out.push(cased);
                if out.len() >= MAX_EN_TYPING_SUGGESTIONS {
                    break;
                }
            }
        }
        out
    }

    fn correct_bangla(
        &self,
        clean: &str,
        words_fst: &Fst<&'static [u8]>,
        learned_corrections: Option<&Vec<NextWordEntry>>,
        context_scores: &HashMap<String, u32, RandomState>,
        learned_bn_vocab: &[String],
    ) -> Vec<String> {
        let input_norm = normalize_bangla(clean);
        let input_coarse = coarse_bangla_key(&input_norm);
        let input_strict = strict_bangla_key(&input_norm);
        if input_coarse.is_empty() {
            return Vec::new();
        }

        let mut learned_map: HashMap<String, u32, RandomState> = HashMap::with_hasher(RandomState::new());
        let mut pool: HashSet<String, RandomState> =
            HashSet::with_capacity_and_hasher(72, RandomState::new());

        if let Some(entries) = learned_corrections {
            for e in entries {
                let norm = normalize_bangla(&e.word);
                if !norm.is_empty() && norm != input_norm {
                    learned_map
                        .entry(norm.clone())
                        .and_modify(|c| *c = (*c).max(e.count))
                        .or_insert(e.count.max(1));
                    pool.insert(norm);
                }
            }
        }

        // 1. Exact coarse phonetic skeleton matches from compiled FST.
        let exact_hits = lookup_coarse_fst(&self.phonetic_fst, &input_coarse, MAX_EXACT_PHONETIC_HITS);
        let exact_hit_count = exact_hits.len();
        for w in exact_hits {
            pool.insert(w);
        }

        // 2. Near-phonetic 1-edit coarse neighbors (vowel slips, voiced/unvoiced swaps, drops).
        if exact_hit_count < 16 {
            let mut near_collected = 0usize;
            for neighbor_key in generate_coarse_neighbors(&input_coarse) {
                if near_collected >= MAX_NEAR_PHONETIC_HITS {
                    break;
                }
                let remaining = MAX_NEAR_PHONETIC_HITS - near_collected;
                for w in lookup_coarse_fst(&self.phonetic_fst, &neighbor_key, remaining.min(10)) {
                    if pool.insert(w) {
                        near_collected += 1;
                        if near_collected >= MAX_NEAR_PHONETIC_HITS {
                            break;
                        }
                    }
                }
            }
        }

        // 3. Prefix/root completions from bangla_words.fst (helpful for clipped speech words).
        if input_norm.chars().count() >= 2
            && let Some(encoded_prefix) = encode_bangla_prefix(&input_norm)
        {
            for w in lookup_word_prefix_fst(words_fst, &encoded_prefix, MAX_ROOT_COMPLETIONS) {
                if w.chars().count() <= input_norm.chars().count() + 5 {
                    pool.insert(w);
                }
            }
        }

        // 4. Common inflection variants of the tapped word present in bangla_words.fst.
        for variant in generate_bangla_inflection_variants(&input_norm) {
            if let Some(encoded) = encode_bangla_prefix(&variant)
                && contains_word_fst(words_fst, &encoded)
            {
                pool.insert(variant);
            }
        }

        // 5. Personal vocabulary and active context predictions that are phonetically close.
        for w in learned_bn_vocab.iter().chain(context_scores.keys()) {
            if !w.chars().any(is_bengali_char) {
                continue;
            }
            let cand_coarse = coarse_bangla_key(w);
            if cand_coarse == input_coarse || edit_distance(&cand_coarse, &input_coarse) <= 1 {
                pool.insert(w.clone());
            }
        }

        pool.remove(&input_norm);
        if pool.is_empty() {
            return Vec::new();
        }

        let input_chars = input_norm.chars().count() as isize;
        let mut scored: Vec<(i64, usize, String)> = Vec::with_capacity(pool.len());

        for cand in pool {
            let cand_coarse = coarse_bangla_key(&cand);
            let cand_strict = strict_bangla_key(&cand);
            let coarse_dist = edit_distance(&cand_coarse, &input_coarse);
            let strict_dist = edit_distance(&cand_strict, &input_strict);
            let char_dist = edit_distance(&cand, &input_norm);
            let cand_chars = cand.chars().count();
            let len_diff = (cand_chars as isize - input_chars).unsigned_abs();
            let is_prefix = cand.starts_with(&input_norm) && len_diff <= 4;
            let learned_count = learned_map.get(&cand).copied().unwrap_or(0);

            if coarse_dist > 2 && !is_prefix && learned_count == 0 {
                continue;
            }

            let mut score: i64 = 0;
            if learned_count > 0 {
                score += 80_000 + (learned_count as i64).min(50) * 8_000;
            }
            if let Some(&ctx_weight) = context_scores.get(&cand) {
                score += 6_000 + (ctx_weight as i64).min(200) * 300;
            }
            score += match coarse_dist {
                0 => 25_000,
                1 => 12_500,
                2 => 3_500,
                d => -((d as i64) * 4_500),
            };
            score -= (strict_dist as i64) * 1_500;
            score -= (char_dist as i64) * 1_200;
            if is_prefix {
                score += 7_000;
            }
            if is_common_bangla_word(&cand) {
                score += 4_500;
            }
            score -= (morphological_penalty(&cand) as i64) * 200;
            score -= (len_diff as i64) * 600;

            scored.push((score, cand_chars, cand));
        }

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        scored
            .into_iter()
            .take(MAX_CORRECTIONS)
            .map(|(_, _, word)| word)
            .collect()
    }

    fn correct_english(
        &self,
        clean: &str,
        learned_corrections: Option<&Vec<NextWordEntry>>,
        context_scores: &HashMap<String, u32, RandomState>,
        learned_en_vocab: &[String],
    ) -> Vec<String> {
        let alpha_count = clean.chars().filter(|c| c.is_ascii_alphabetic()).count();
        let is_all_caps = alpha_count > 1
            && clean
                .chars()
                .filter(|c| c.is_ascii_alphabetic())
                .all(|c| c.is_ascii_uppercase());
        let is_title_case =
            !is_all_caps && clean.chars().next().is_some_and(|c| c.is_ascii_uppercase());

        let normalized_input = clean.replace('’', "'");
        let lower = normalized_input.to_ascii_lowercase();
        let input_phon = english_phonetic_key(&lower);
        let input_len = lower.chars().count();

        let mut learned_map: HashMap<String, u32, RandomState> = HashMap::with_hasher(RandomState::new());
        let mut homophones: HashSet<String, RandomState> = HashSet::with_hasher(RandomState::new());
        let mut pool: HashSet<String, RandomState> =
            HashSet::with_capacity_and_hasher(64, RandomState::new());

        if let Some(entries) = learned_corrections {
            for e in entries {
                let lw = e.word.trim().replace('’', "'").to_ascii_lowercase();
                if !lw.is_empty() && lw != lower {
                    learned_map
                        .entry(lw.clone())
                        .and_modify(|c| *c = (*c).max(e.count))
                        .or_insert(e.count.max(1));
                    pool.insert(lw);
                }
            }
        }

        for &(slip, fixed) in EN_CONTRACTION_FIXES {
            if lower == slip {
                homophones.insert(fixed.to_string());
                pool.insert(fixed.to_string());
            } else if lower == fixed {
                pool.insert(slip.to_string());
            }
        }

        for &group in EN_HOMOPHONE_GROUPS {
            if group.iter().any(|&w| w.eq_ignore_ascii_case(&lower)) {
                for &member in group {
                    let ml = member.to_ascii_lowercase();
                    if ml != lower {
                        homophones.insert(ml.clone());
                        pool.insert(ml);
                    }
                }
            }
        }

        // Fast O(1) English phonetic bucket lookup + 1-edit phonetic neighbors if needed.
        if let Some(hits) = self.en_phonetic_buckets.get(&input_phon) {
            for w in hits.iter().take(24) {
                if w != &lower {
                    pool.insert(w.clone());
                }
            }
        }

        let max_ed = if input_len <= 2 { 1 } else { 2 };
        for w in &self.en_words {
            if w == &lower {
                continue;
            }
            let len_diff = w.len().abs_diff(lower.len());
            if len_diff > 2 && english_phonetic_key(w) != input_phon {
                continue;
            }
            let ed = edit_distance(w, &lower);
            if ed <= max_ed || (ed <= 3 && english_phonetic_key(w) == input_phon) {
                pool.insert(w.clone());
            }
        }

        for w in learned_en_vocab.iter().chain(context_scores.keys()) {
            let norm = w.replace('’', "'");
            if !norm.is_ascii() {
                continue;
            }
            let lw = norm.to_ascii_lowercase();
            if lw == lower || lw.is_empty() {
                continue;
            }
            if edit_distance(&lw, &lower) <= max_ed || english_phonetic_key(&lw) == input_phon {
                pool.insert(lw);
            }
        }

        pool.remove(&lower);
        if pool.is_empty() {
            return Vec::new();
        }

        let lower_first = lower.as_bytes().first().copied();
        let mut scored: Vec<(i64, usize, String)> = Vec::with_capacity(pool.len());

        for cand in pool {
            let char_dist = edit_distance(&cand, &lower);
            let cand_phon = english_phonetic_key(&cand);
            let phon_dist = edit_distance(&cand_phon, &input_phon);
            let len_diff = cand.len().abs_diff(lower.len());
            let learned_count = learned_map.get(&cand).copied().unwrap_or(0);

            let mut score: i64 = 0;
            if learned_count > 0 {
                score += 80_000 + (learned_count as i64).min(50) * 8_000;
            }
            if homophones.contains(&cand) {
                score += 28_000;
            }
            if let Some(&ctx_weight) = context_scores.get(&cand) {
                score += 6_000 + (ctx_weight as i64).min(200) * 300;
            }
            score += match phon_dist {
                0 => 20_000,
                1 => 10_000,
                d => -((d as i64) * 3_000),
            };
            score -= (char_dist as i64) * 3_500;
            if cand.as_bytes().first().copied() == lower_first {
                score += 2_000;
            }
            score -= (len_diff as i64) * 800;

            scored.push((score, cand.len(), cand));
        }

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        let mut seen: HashSet<String, RandomState> =
            HashSet::with_capacity_and_hasher(MAX_CORRECTIONS, RandomState::new());
        let mut out = Vec::with_capacity(MAX_CORRECTIONS);

        for (_, _, cand) in scored {
            let cased = apply_english_case(&cand, is_all_caps, is_title_case);
            if cased != clean && cased != normalized_input && seen.insert(cased.clone()) {
                out.push(cased);
                if out.len() >= MAX_CORRECTIONS {
                    break;
                }
            }
        }
        out
    }

    fn correct_learned_script_word(
        &self,
        clean: &str,
        learned_corrections: Option<&Vec<NextWordEntry>>,
        context_scores: &HashMap<String, u32, RandomState>,
        learned_vocab: &[String],
    ) -> Vec<String> {
        let mut learned_map: HashMap<String, u32, RandomState> = HashMap::with_hasher(RandomState::new());
        let mut pool: HashSet<String, RandomState> =
            HashSet::with_capacity_and_hasher(32, RandomState::new());

        if let Some(entries) = learned_corrections {
            for e in entries {
                let w = e.word.trim();
                if !w.is_empty() && w != clean {
                    learned_map
                        .entry(w.to_string())
                        .and_modify(|c| *c = (*c).max(e.count))
                        .or_insert(e.count.max(1));
                    pool.insert(w.to_string());
                }
            }
        }

        let input_chars = clean.chars().count();
        let max_ed = if input_chars <= 3 { 1 } else { 2 };
        let prefix_two: String = clean.chars().take(2).collect();

        for w in learned_vocab.iter().chain(context_scores.keys()) {
            let cand = w.trim();
            if cand.is_empty() || cand == clean {
                continue;
            }
            let same_prefix = input_chars >= 2 && cand.starts_with(&prefix_two);
            if same_prefix || edit_distance(cand, clean) <= max_ed {
                pool.insert(cand.to_string());
            }
        }

        pool.remove(clean);
        if pool.is_empty() {
            return Vec::new();
        }

        let mut scored: Vec<(i64, usize, String)> = Vec::with_capacity(pool.len());
        for cand in pool {
            let ed = edit_distance(&cand, clean);
            let learned_count = learned_map.get(&cand).copied().unwrap_or(0);
            let mut score: i64 = 0;
            if learned_count > 0 {
                score += 80_000 + (learned_count as i64).min(50) * 8_000;
            }
            if let Some(&ctx_weight) = context_scores.get(&cand) {
                score += 6_000 + (ctx_weight as i64).min(200) * 300;
            }
            if input_chars >= 2 && cand.starts_with(&prefix_two) {
                score += 4_000;
            }
            score -= (ed as i64) * 3_000;
            scored.push((score, cand.chars().count(), cand));
        }

        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
        });

        scored
            .into_iter()
            .take(MAX_CORRECTIONS)
            .map(|(_, _, w)| w)
            .collect()
    }
}

fn insert_best_score(pool: &mut HashMap<String, i64, RandomState>, cand: String, score: i64) {
    pool.entry(cand)
        .and_modify(|s| {
            if score > *s {
                *s = score;
            }
        })
        .or_insert(score);
}

fn is_bengali_char(ch: char) -> bool {
    ('\u{0980}'..='\u{09FF}').contains(&ch)
}

fn apply_english_case(word: &str, all_caps: bool, title_case: bool) -> String {
    if word == "i" || word.starts_with("i'") {
        if all_caps {
            return word.to_ascii_uppercase();
        }
        if title_case || word.starts_with("i'") {
            let mut out = String::with_capacity(word.len());
            out.push('I');
            out.push_str(&word[1..]);
            return out;
        }
        return word.to_string();
    }
    if all_caps {
        return word.to_ascii_uppercase();
    }
    if title_case {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            let mut out = String::with_capacity(word.len());
            out.push(first.to_ascii_uppercase());
            out.push_str(chars.as_str());
            return out;
        }
    }
    word.to_string()
}

fn lookup_coarse_fst(
    phonetic_fst: &Fst<&'static [u8]>,
    coarse_key: &str,
    max_hits: usize,
) -> Vec<String> {
    if coarse_key.is_empty() || max_hits == 0 {
        return Vec::new();
    }
    let mut node = phonetic_fst.root();
    for &b in coarse_key.as_bytes() {
        let Some(idx) = node.find_input(b) else {
            return Vec::new();
        };
        node = phonetic_fst.node(node.transition_addr(idx));
    }
    let Some(tab_idx) = node.find_input(b'\t') else {
        return Vec::new();
    };
    let start_addr = node.transition_addr(tab_idx);

    let mut out = Vec::with_capacity(max_hits.min(32));
    let mut queue: VecDeque<(usize, Vec<u8>)> = VecDeque::with_capacity(64);
    queue.push_back((start_addr, Vec::new()));

    while let Some((addr, bytes)) = queue.pop_front() {
        let n = phonetic_fst.node(addr);
        if n.is_final()
            && !bytes.is_empty()
            && let Some(word) = decode_bangla_bytes(&bytes)
        {
            out.push(word);
            if out.len() >= max_hits {
                break;
            }
        }
        for trans in n.transitions() {
            let mut next = Vec::with_capacity(bytes.len() + 1);
            next.extend_from_slice(&bytes);
            next.push(trans.inp);
            queue.push_back((trans.addr, next));
        }
    }
    out
}

fn lookup_word_prefix_fst(
    words_fst: &Fst<&'static [u8]>,
    encoded_prefix: &[u8],
    max_hits: usize,
) -> Vec<String> {
    let mut node = words_fst.root();
    for &b in encoded_prefix {
        let Some(idx) = node.find_input(b) else {
            return Vec::new();
        };
        node = words_fst.node(node.transition_addr(idx));
    }

    let mut out = Vec::with_capacity(max_hits);
    let mut queue: VecDeque<(usize, Vec<u8>)> = VecDeque::with_capacity(64);
    queue.push_back((node.addr(), encoded_prefix.to_vec()));

    while let Some((addr, bytes)) = queue.pop_front() {
        let n = words_fst.node(addr);
        if n.is_final()
            && bytes.len() > encoded_prefix.len()
            && let Some(word) = decode_bangla_bytes(&bytes)
        {
            out.push(word);
            if out.len() >= max_hits {
                break;
            }
        }
        for trans in n.transitions() {
            let mut next = Vec::with_capacity(bytes.len() + 1);
            next.extend_from_slice(&bytes);
            next.push(trans.inp);
            queue.push_back((trans.addr, next));
        }
    }
    out
}

fn contains_word_fst(words_fst: &Fst<&'static [u8]>, encoded: &[u8]) -> bool {
    let mut node = words_fst.root();
    for &b in encoded {
        let Some(idx) = node.find_input(b) else {
            return false;
        };
        node = words_fst.node(node.transition_addr(idx));
    }
    node.is_final()
}

fn generate_coarse_neighbors(coarse: &str) -> Vec<String> {
    let bytes = coarse.as_bytes();
    let mut out = Vec::with_capacity(40);
    let mut seen: HashSet<String, RandomState> = HashSet::with_hasher(RandomState::new());

    // Vowel insertions inside short/medium skeletons (e.g., "pra" -> "pora" for পরা -> পোড়া).
    for i in 1..bytes.len() {
        for &v in b"aoiue" {
            let mut buf = Vec::with_capacity(bytes.len() + 1);
            buf.extend_from_slice(&bytes[..i]);
            buf.push(v);
            buf.extend_from_slice(&bytes[i..]);
            if let Ok(s) = String::from_utf8(buf)
                && seen.insert(s.clone())
            {
                out.push(s);
            }
        }
    }

    // Vowel substitutions + common consonant confusions (t<->d, k<->g, p<->b, s<->c, r<->l, n<->m).
    for i in 0..bytes.len() {
        let alts: &[u8] = match bytes[i] {
            b'a' => b"oiue",
            b'o' => b"aui",
            b'i' => b"ea",
            b'u' => b"oa",
            b'e' => b"ai",
            b't' => b"d",
            b'd' => b"t",
            b'k' => b"g",
            b'g' => b"k",
            b'p' => b"b",
            b'b' => b"p",
            b's' => b"c",
            b'c' => b"s",
            b'r' => b"l",
            b'l' => b"r",
            b'n' => b"m",
            b'm' => b"n",
            _ => b"",
        };
        for &alt in alts {
            let mut buf = bytes.to_vec();
            buf[i] = alt;
            if let Ok(s) = String::from_utf8(buf)
                && seen.insert(s.clone())
            {
                out.push(s);
            }
        }
    }

    // Single character deletion (when ASR adds an extra vowel/sound).
    if bytes.len() >= 3 {
        for i in 0..bytes.len() {
            let mut buf = Vec::with_capacity(bytes.len() - 1);
            buf.extend_from_slice(&bytes[..i]);
            buf.extend_from_slice(&bytes[i + 1..]);
            if let Ok(s) = String::from_utf8(buf)
                && seen.insert(s.clone())
            {
                out.push(s);
            }
        }
    }

    out
}

fn generate_bangla_inflection_variants(word: &str) -> Vec<String> {
    const SUFFIXES: &[&str] = &[
        "গুলো", "ছেন", "ছি", "ছো", "ছে", "তে", "টা", "টি", "ায়", "য়", "র", "ের", "া", "ি", "ী", "ে", "ো",
    ];
    let mut out = Vec::new();
    let mut stem = word;
    for suf in SUFFIXES {
        if let Some(stripped) = word.strip_suffix(suf)
            && stripped.chars().count() >= 2
        {
            out.push(stripped.to_string());
            stem = stripped;
            break;
        }
    }
    for suf in ["া", "ি", "ে", "ো", "তে", "র", "টা", "গুলো", "ছে", "ছি", "ছো", "ছেন"] {
        let mut candidate = String::with_capacity(stem.len() + suf.len());
        candidate.push_str(stem);
        candidate.push_str(suf);
        if candidate != word {
            out.push(candidate);
        }
    }
    out
}

fn english_phonetic_key(lower: &str) -> String {
    let mut s = lower.replace('’', "'");
    if s.starts_with("kn") || s.starts_with("gn") || s.starts_with("pn") || s.starts_with("wr") || s.starts_with("ps") {
        s.remove(0);
    }
    s = s
        .replace("tion", "sn")
        .replace("sion", "sn")
        .replace("ough", "o")
        .replace("igh", "i")
        .replace("ph", "f")
        .replace("ck", "k")
        .replace("qu", "kw")
        .replace("ee", "i")
        .replace("ea", "i")
        .replace("ie", "i")
        .replace("ei", "i")
        .replace("oo", "u")
        .replace("gh", "");
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        let mapped = match ch {
            'c' => {
                if matches!(chars.get(idx + 1), Some('e' | 'i' | 'y')) {
                    's'
                } else {
                    'k'
                }
            }
            'q' => 'k',
            'z' => 's',
            'x' => {
                out.push('k');
                's'
            }
            'w' | 'h' if idx > 0 => continue,
            'e' if idx + 1 == chars.len() && chars.len() > 2 => continue,
            other => other,
        };
        if !out.ends_with(mapped) {
            out.push(mapped);
        }
    }
    out
}
