//! Tests for decomposed text: the encoder accepts the canonical
//! decomposition of a character, and Hangul jamo.
//!
//! Most of these tests read only the tables. The last test also reads
//! `data/unicode/UnicodeData.txt`. It has its own decomposition code, which
//! is independent of the generator. Without the file, it writes a notice and
//! stops.

use std::collections::HashMap;
use std::path::PathBuf;

use mac_encoding::Encoding;

#[test]
fn a_decomposed_letter_encodes_as_the_composed_letter() {
    let roman = Encoding::Roman;
    assert_eq!(roman.encode("e\u{0301}").unwrap(), [0x8E]); // é
    assert_eq!(roman.encode("Cafe\u{0301}").unwrap(), b"Caf\x8E");
    assert_eq!(roman.encode("u\u{0308}ber").unwrap(), b"\x9Fber"); // ü
    assert_eq!(roman.encode("=\u{0338}").unwrap(), [0xAD]); // ≠
                                                            // Greek ΐ: the full decomposition and the decomposition of one step.
    let greek = Encoding::Greek;
    let composed = greek.encode("\u{0390}").unwrap();
    assert_eq!(greek.encode("\u{03B9}\u{0308}\u{0301}").unwrap(), composed);
    assert_eq!(greek.encode("\u{03CA}\u{0301}").unwrap(), composed);
}

#[test]
fn a_mark_with_no_composed_letter_is_still_an_error() {
    let error = Encoding::Roman.encode("q\u{0301}").unwrap_err();
    assert_eq!((error.code_point, error.index), ('\u{0301}', 1));
    // The marks must be in the canonical sequence.
    assert!(Encoding::Roman.encode("e\u{0301}\u{0308}").is_err());
}

#[test]
fn a_singleton_is_not_changed() {
    // U+212A KELVIN SIGN is equivalent to `K`, but it has no code.
    // CoreFoundation also gives an error.
    assert!(Encoding::Roman.encode("\u{212A}").is_err());
}

#[test]
fn the_decoder_does_not_change() {
    assert_eq!(Encoding::Roman.decode(&[0x65, 0x8E]), "eé");
}

#[cfg(feature = "cjk")]
#[test]
fn kana_and_jamo_encode_as_the_composed_character() {
    let japanese = Encoding::Japanese;
    assert_eq!(
        japanese.encode("か\u{3099}").unwrap(),
        japanese.encode("が").unwrap()
    );
    let korean = Encoding::Korean;
    let gak = korean.encode("각").unwrap();
    assert_eq!(korean.encode("\u{1100}\u{1161}\u{11A8}").unwrap(), gak);
    assert_eq!(korean.encode("가\u{11A8}").unwrap(), gak);
    let ga = korean.encode("가").unwrap();
    assert_eq!(korean.encode("\u{1100}\u{1161}").unwrap(), ga);
    // A syllable that Mac OS Korean does not have: 똠 is not in KS X 1001.
    // The leading consonant and the vowel have no code alone.
    assert!(korean.encode("\u{1104}\u{1169}\u{11B7}").is_err());
}

/// Gives the jamo of a Hangul syllable: a leading consonant, a vowel, and a
/// trailing consonant if it has one. Section 3.12 of The Unicode Standard
/// gives the formula.
#[cfg(feature = "cjk")]
fn jamo(syllable: char) -> Option<Vec<char>> {
    let s = u32::from(syllable)
        .checked_sub(0xAC00)
        .filter(|s| *s < 11_172)?;
    let mut out = vec![
        char::from_u32(0x1100 + s / (21 * 28))?,
        char::from_u32(0x1161 + s % (21 * 28) / 28)?,
    ];
    if s % 28 != 0 {
        out.push(char::from_u32(0x11A7 + s % 28)?);
    }
    Some(out)
}

#[cfg(feature = "cjk")]
#[test]
fn a_sequence_that_starts_with_a_syllable_accepts_jamo() {
    // Mac OS Korean has codes for a syllable with a mark after it, for
    // example 운 and U+20DE. The test finds these codes with the decoder.
    // The text with the syllable as jamo must encode to the same code, in
    // one part and with the jamo in a different part.
    let korean = Encoding::Korean;
    let mut found = 0;
    for lead in 0xA1..=0xFEu8 {
        for trail in 0x41..=0xFEu8 {
            let Ok(text) = korean.decode_strict(&[lead, trail]) else {
                continue;
            };
            let mut chars = text.chars();
            let Some(syllable) = chars.next() else {
                continue;
            };
            let marks: String = chars.collect();
            let Some(parts) = jamo(syllable).filter(|_| !marks.is_empty()) else {
                continue;
            };
            found += 1;
            let jamo: String = parts.iter().collect();
            let decomposed = format!("{jamo}{marks}");
            assert_eq!(
                korean.encode(&decomposed).unwrap(),
                [lead, trail],
                "{text:?}"
            );
            if let [l, v, t] = parts[..] {
                // The syllable with no trailing consonant, and then the
                // trailing consonant as a jamo.
                let lv = korean.decode(&korean.encode(&format!("{l}{v}")).unwrap());
                let mixed = format!("{lv}{t}{marks}");
                assert_eq!(korean.encode(&mixed).unwrap(), [lead, trail], "{text:?}");
            }
            let mut encoder = korean.new_encoder();
            let mut out = encoder.encode(&jamo, false).unwrap();
            assert!(encoder.is_waiting(), "{text:?}");
            out.extend(encoder.encode(&marks, true).unwrap());
            assert_eq!(out, [lead, trail], "{text:?}");
        }
    }
    assert!(found > 100, "found only {found} codes");
}

#[cfg(feature = "cjk")]
#[test]
fn a_stream_waits_for_the_rest_of_a_syllable() {
    let korean = Encoding::Korean;
    let whole = korean.encode("\u{1100}\u{1161}\u{11A8}").unwrap();
    let mut encoder = korean.new_encoder();
    let mut out = encoder.encode("\u{1100}", false).unwrap();
    out.extend(encoder.encode("\u{1161}", false).unwrap());
    assert!(encoder.is_waiting());
    out.extend(encoder.encode("\u{11A8}", true).unwrap());
    assert_eq!(out, whole);
}

#[test]
fn a_stream_waits_for_a_mark() {
    let mut encoder = Encoding::Roman.new_encoder();
    let mut out = encoder.encode("Caf", false).unwrap();
    out.extend(encoder.encode("e", false).unwrap());
    assert!(encoder.is_waiting());
    out.extend(encoder.encode("\u{0301}", true).unwrap());
    assert_eq!(out, b"Caf\x8E");
}

#[test]
fn text_from_two_codes_encodes_to_text_that_decodes_the_same() {
    // A decomposed form must not change the result for text that the
    // decoder writes. The test examines each pair of bytes of each
    // single-byte encoding.
    for encoding in mac_encoding::ALL.iter().copied() {
        if encoding.decode(&[0x81, 0x40]).chars().count() == 1 {
            continue; // a CJK encoding
        }
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                let text = encoding.decode(&[a, b]);
                if let Ok(bytes) = encoding.encode(&text) {
                    assert_eq!(encoding.decode(&bytes), text, "{encoding}: {a:02X} {b:02X}");
                }
            }
        }
    }
}

/// The canonical decompositions and combining classes in `UnicodeData.txt`.
struct Ucd {
    decomposition: HashMap<char, Vec<char>>,
    class: HashMap<char, u8>,
}

fn ucd() -> Option<Ucd> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/unicode/UnicodeData.txt");
    let Ok(source) = std::fs::read_to_string(&path) else {
        eprintln!(
            "decomposition test stopped: {} does not exist. Do ./scripts/fetch-sources.sh.",
            path.display()
        );
        return None;
    };
    let mut ucd = Ucd {
        decomposition: HashMap::new(),
        class: HashMap::new(),
    };
    for line in source.lines() {
        let fields: Vec<&str> = line.split(';').collect();
        let Some(c) = u32::from_str_radix(fields[0], 16)
            .ok()
            .and_then(char::from_u32)
        else {
            continue;
        };
        let class: u8 = fields[3].parse().unwrap();
        if class > 0 {
            ucd.class.insert(c, class);
        }
        if !fields[5].is_empty() && !fields[5].starts_with('<') {
            let parts = fields[5]
                .split(' ')
                .map(|h| char::from_u32(u32::from_str_radix(h, 16).unwrap()).unwrap())
                .collect();
            ucd.decomposition.insert(c, parts);
        }
    }
    Some(ucd)
}

impl Ucd {
    fn nfd(&self, text: &str) -> Vec<char> {
        let mut out = Vec::new();
        let mut stack: Vec<char> = text.chars().rev().collect();
        while let Some(c) = stack.pop() {
            match self.decomposition.get(&c) {
                Some(parts) => stack.extend(parts.iter().rev()),
                None => out.push(c),
            }
        }
        // The canonical sequence: sort each run of marks by class. The sort is
        // stable.
        let mut i = 0;
        while i < out.len() {
            let start = i;
            while i < out.len() && self.class.contains_key(&out[i]) {
                i += 1;
            }
            out[start..i].sort_by_key(|c| self.class[c]);
            i = i.max(start + 1);
        }
        out
    }
}

#[test]
fn each_composed_mapping_encodes_from_its_decomposition() {
    let Some(ucd) = ucd() else { return };
    let mut checked = 0;
    for encoding in mac_encoding::ALL.iter().copied() {
        for value in 0..=0xFFFFu32 {
            let Some(c) = char::from_u32(value) else {
                continue;
            };
            let Some(parts) = ucd.decomposition.get(&c) else {
                continue;
            };
            if parts.len() < 2 || encoding.encode(&c.to_string()).is_err() {
                continue;
            }
            let decomposed: String = ucd.nfd(&c.to_string()).into_iter().collect();
            let bytes = encoding
                .encode(&decomposed)
                .unwrap_or_else(|e| panic!("{encoding}: U+{value:04X} decomposed: {e}"));
            // The bytes show the same text, or a text with the same
            // decomposition.
            let shown = encoding.decode(&bytes);
            assert_eq!(
                ucd.nfd(&shown),
                ucd.nfd(&c.to_string()),
                "{encoding}: U+{value:04X} decomposed encodes to {bytes:02X?}"
            );
            checked += 1;
        }
    }
    eprintln!("checked {checked} composed mappings");
    assert!(checked > 500, "checked only {checked}");
}
