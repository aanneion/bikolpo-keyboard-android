//! Deterministic Bengali normalization and dual-granularity phonetic keys,
//! shared between `build.rs` and runtime correction in `corrector.rs`.

pub fn normalize_bangla(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if i + 1 < chars.len() {
            let next = chars[i + 1];
            let combined = match (ch, next) {
                ('\u{09A1}', '\u{09BC}') => Some('\u{09DC}'), // ড + ় -> ড়
                ('\u{09A2}', '\u{09BC}') => Some('\u{09DD}'), // ঢ + ় -> ঢ়
                ('\u{09AF}', '\u{09BC}') => Some('\u{09DF}'), // য + ় -> য়
                ('\u{09C7}', '\u{09BE}') => Some('\u{09CB}'), // ে + া -> ো
                ('\u{09C7}', '\u{09D7}') => Some('\u{09CC}'), // ে + ৗ -> ৌ
                _ => None,
            };
            if let Some(c) = combined {
                out.push(c);
                i += 2;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

#[allow(dead_code)]
pub fn strict_bangla_key(word: &str) -> String {
    let norm = normalize_bangla(word);
    let mut out = String::with_capacity(norm.chars().count());
    let mut last: Option<char> = None;

    for ch in norm.chars() {
        let mapped = match ch {
            'অ' | 'আ' | 'া' => Some('a'),
            'ই' | 'ঈ' | 'ি' | 'ী' => Some('i'),
            'উ' | 'ঊ' | 'ু' | 'ূ' => Some('u'),
            'এ' | 'ঐ' | 'ে' | 'ৈ' => Some('e'),
            'ও' | 'ঔ' | 'ো' | 'ৌ' => Some('o'),
            'ঋ' | 'ৃ' | 'র' | 'ড়' | 'ঢ়' => Some('r'),
            'ক' => Some('k'),
            'খ' => Some('K'),
            'গ' => Some('g'),
            'ঘ' => Some('G'),
            'ঙ' | 'ং' => Some('N'),
            'চ' => Some('c'),
            'ছ' => Some('C'),
            'জ' | 'য' => Some('j'),
            'ঝ' => Some('J'),
            'ঞ' | 'ণ' | 'ন' => Some('n'),
            'ট' => Some('T'),
            'ঠ' => Some('W'),
            'ড' => Some('D'),
            'ঢ' => Some('Q'),
            'ত' | 'ৎ' => Some('t'),
            'থ' => Some('F'),
            'দ' => Some('d'),
            'ধ' => Some('V'),
            'প' => Some('p'),
            'ফ' => Some('f'),
            'ব' => Some('b'),
            'ভ' => Some('v'),
            'ম' => Some('m'),
            'ল' => Some('l'),
            'য়' => Some('y'),
            'শ' | 'ষ' | 'স' => Some('s'),
            'হ' | 'ঃ' => Some('h'),
            // Drop chandrabindu, nukta, hasanta, ZWJ/ZWNJ
            'ঁ' | '়' | '\u{09CD}' | '\u{200C}' | '\u{200D}' => None,
            _ => None,
        };
        if let Some(m) = mapped
            && last != Some(m)
        {
            out.push(m);
            last = Some(m);
        }
    }
    out
}

pub fn coarse_bangla_key(word: &str) -> String {
    let norm = normalize_bangla(word);
    let mut out = String::with_capacity(norm.chars().count());
    let mut last: Option<char> = None;

    for ch in norm.chars() {
        let mapped = match ch {
            'অ' | 'আ' | 'া' => Some('a'),
            'ই' | 'ঈ' | 'ি' | 'ী' => Some('i'),
            'উ' | 'ঊ' | 'ু' | 'ূ' => Some('u'),
            'এ' | 'ঐ' | 'ে' | 'ৈ' => Some('e'),
            'ও' | 'ঔ' | 'ো' | 'ৌ' => Some('o'),
            'ঋ' | 'ৃ' | 'র' | 'ড়' | 'ঢ়' => Some('r'),
            'ক' | 'খ' => Some('k'),
            'গ' | 'ঘ' => Some('g'),
            'ঙ' | 'ং' => Some('N'),
            'চ' | 'ছ' => Some('c'),
            'জ' | 'ঝ' | 'য' => Some('j'),
            'ঞ' | 'ণ' | 'ন' => Some('n'),
            'ট' | 'ঠ' | 'ত' | 'থ' | 'ৎ' => Some('t'),
            'ড' | 'ঢ' | 'দ' | 'ধ' => Some('d'),
            'প' | 'ফ' => Some('p'),
            'ব' | 'ভ' => Some('b'),
            'ম' => Some('m'),
            'ল' => Some('l'),
            'য়' => Some('y'),
            'শ' | 'ষ' | 'স' => Some('s'),
            'হ' | 'ঃ' => Some('h'),
            'ঁ' | '়' | '\u{09CD}' | '\u{200C}' | '\u{200D}' => None,
            _ => None,
        };
        if let Some(m) = mapped
            && last != Some(m)
        {
            out.push(m);
            last = Some(m);
        }
    }
    out
}

#[allow(dead_code)]
pub fn encode_bangla_bytes(word: &str, out: &mut Vec<u8>) -> bool {
    out.clear();
    for ch in word.chars() {
        let code = ch as u32;
        if (0x0980..=0x09FF).contains(&code) {
            out.push((code - 0x0900) as u8);
        } else if code == 0x200C {
            out.push(0x0C);
        } else if code == 0x2E {
            out.push(0x2E);
        } else {
            return false;
        }
    }
    !out.is_empty()
}
