use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::env;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::PathBuf;

use fst::MapBuilder;
use fst::raw::Builder;

#[path = "src/phonetic_skeleton.rs"]
mod phonetic_skeleton;

use phonetic_skeleton::{coarse_bangla_key, encode_bangla_bytes, normalize_bangla};

fn build_fst(path: &PathBuf, entries: BTreeSet<Vec<u8>>) {
    let file = File::create(path).expect("failed to create FST file");
    let mut builder = Builder::new(BufWriter::new(file)).expect("failed to init FST builder");
    for entry in entries {
        builder.add(&entry).expect("failed to add entry to FST");
    }
    builder.finish().expect("failed to finish FST");
}

fn build_roman_tsv_fst(tsv_path: &PathBuf, out_path: &PathBuf) {
    let raw = fs::read_to_string(tsv_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", tsv_path.display()));
    let mut entries: BTreeMap<Vec<u8>, u64> = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(3, '\t');
        let Some(roman) = parts.next() else { continue };
        let Some(native) = parts.next() else { continue };
        let score: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
        let r = roman.trim();
        let n = native.trim();
        if r.is_empty() || n.is_empty() {
            continue;
        }
        let mut key = Vec::with_capacity(r.len() + 1 + n.len());
        key.extend_from_slice(r.as_bytes());
        key.push(b'\t');
        key.extend_from_slice(n.as_bytes());
        entries
            .entry(key)
            .and_modify(|prev| {
                if score > *prev {
                    *prev = score;
                }
            })
            .or_insert(score);
    }

    let file = File::create(out_path)
        .unwrap_or_else(|e| panic!("failed to create {}: {e}", out_path.display()));
    let mut builder = MapBuilder::new(BufWriter::new(file)).expect("failed to init MapBuilder");
    for (key, score) in entries {
        builder.insert(&key, score).expect("failed to insert FST map entry");
    }
    builder.finish().expect("failed to finish FST map");
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let dict_path = manifest_dir.join("../.tmp/riti/data/dictionary.json");
    let en_dict_path = manifest_dir.join("data/english_words.txt");
    let ur_tsv_path = manifest_dir.join("data/urdu_roman.tsv");
    let hi_tsv_path = manifest_dir.join("data/hindi_roman.tsv");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/phonetic_skeleton.rs");
    println!("cargo:rerun-if-changed={}", dict_path.display());
    println!("cargo:rerun-if-changed={}", en_dict_path.display());
    println!("cargo:rerun-if-changed=data/urdu_roman.tsv");
    println!("cargo:rerun-if-changed=data/hindi_roman.tsv");

    let raw_bytes = fs::read(&dict_path).expect("failed to read dictionary.json in .tmp/riti/data");
    let groups: HashMap<String, Vec<String>> =
        serde_json::from_slice(&raw_bytes).expect("failed to parse dictionary.json");

    let mut encoded_words = BTreeSet::new();
    let mut phonetic_entries = BTreeSet::new();
    let mut scratch = Vec::with_capacity(48);

    for group in groups.into_values() {
        for word in group {
            let normalized = normalize_bangla(&word);
            if encode_bangla_bytes(&normalized, &mut scratch) {
                encoded_words.insert(scratch.clone());

                if should_index_phonetically(&normalized) {
                    let coarse = coarse_bangla_key(&normalized);
                    if !coarse.is_empty() {
                        let mut entry = Vec::with_capacity(coarse.len() + 1 + scratch.len());
                        entry.extend_from_slice(coarse.as_bytes());
                        entry.push(b'\t');
                        entry.extend_from_slice(&scratch);
                        phonetic_entries.insert(entry);
                    }
                }
            }
        }
    }

    let en_raw = fs::read_to_string(&en_dict_path).expect("failed to read data/english_words.txt");
    let mut en_entries = BTreeSet::new();
    for line in en_raw.lines() {
        let w = line.trim().to_ascii_lowercase();
        if !w.is_empty() && w.is_ascii() {
            en_entries.insert(w.into_bytes());
        }
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    build_fst(&out_dir.join("bangla_words.fst"), encoded_words);
    build_fst(&out_dir.join("bangla_phonetic.fst"), phonetic_entries);
    build_fst(&out_dir.join("english_words.fst"), en_entries);
    build_roman_tsv_fst(&ur_tsv_path, &out_dir.join("urdu_roman.fst"));
    build_roman_tsv_fst(&hi_tsv_path, &out_dir.join("hindi_roman.fst"));
}

fn should_index_phonetically(word: &str) -> bool {
    const ARCHAIC: &[&str] = &[
        "ইতে", "ইয়া", "ছিলাম", "ছিলেন", "ছিলি", "ছিলে", "ছিলুম", "চ্ছিস", "চ্ছিনু",
        "ইতাম", "ইতেন", "ইলাম", "ইলেন", "ইবেন",
    ];
    if ARCHAIC.iter().any(|p| word.contains(p)) {
        return false;
    }
    let char_len = word.chars().count();
    if char_len <= 6 {
        return true;
    }
    // Keep common 7-10 char root words while skipping heavily suffixed forms to keep APK < 6 MB.
    if char_len <= 7 {
        const HEAVY_ENDINGS: &[&str] = &[
            "গুলো", "ভাবে", "দের", "টার", "টির", "টায়", "য়ের", "য়েও", "তেও", "কেও",
            "তে", "কে", "টা", "টি", "ের", "য়ে", "ে", "য়", "র", "া", "ি", "ী", "ো", "ও", "ই",
        ];
        return !HEAVY_ENDINGS.iter().any(|suf| word.ends_with(suf));
    }
    false
}
