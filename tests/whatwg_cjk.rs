//! Compares the CJK encodings with the index files of the standard.
//!
//! The standard does not have Apple's CJK encodings. But each of them
//! extends a standard that it has: Shift-JIS (`index-jis0208.txt`), Big5
//! (`index-big5.txt`), GB 2312 in GBK (`index-gb18030.txt`), and KS X 1001
//! in EUC-KR (`index-euc-kr.txt`). The generator does not read these files.
//! Thus these tests compare tables that have different sources.
//!
//! Apple's tables and the standard disagree in three types of code:
//!
//! - Apple's additions. Apple uses some ranges for its own characters, and
//!   the standard uses them for other characters. These tests do not
//!   examine those ranges.
//! - Apple's variants. A text with a transcoding hint (U+F860 to U+F87F) is
//!   Apple's variant of a standard character. These tests do not examine
//!   those codes.
//! - Different choices for the same character. For example, Apple maps
//!   Shift-JIS `0x8160` to WAVE DASH and the standard maps it to FULLWIDTH
//!   TILDE. [`DIFFERENT`] gives each of these codes. If the list changes,
//!   these tests fail.
//!
//! The repository does not contain the index files. Do
//! `./scripts/fetch-sources.sh` to make these tests run. Without the files,
//! the tests write a notice and stop.

#![cfg(feature = "cjk")]

use std::collections::HashMap;
use std::path::PathBuf;

use mac_encoding::Encoding;

/// One CJK encoding and the index file of the standard that it extends.
struct Case {
    encoding: Encoding,
    /// The name of the index file, without `index-` and `.txt`.
    index: &'static str,
    /// The identifier in the index file. A change to the file makes the test
    /// fail. Examine the differences again before you change it.
    identifier: &'static str,
    /// Gives the pointer of a code in the index, or `None` if the standard
    /// gives no pointer to the code.
    pointer: fn(u8, u8) -> Option<u32>,
    /// Tells you if the code is in a range that Apple uses for its own
    /// characters, and that the standard uses for other characters.
    apple_range: fn(u16) -> bool,
    /// Gives the code point for a pointer that the decoder of the standard
    /// maps with a rule, and not with the index file.
    rule: fn(u32) -> Option<u32>,
}

/// The pointer rules of the Shift_JIS, Big5, gb18030, and EUC-KR decoders
/// in the standard, sections 13.3.1, 12.1.1, 11.2.1, and 14.1.1.
const CASES: [Case; 4] = [
    Case {
        encoding: Encoding::Japanese,
        index: "jis0208",
        identifier: "cbaa91f3deb7d0841faf5c33041fc15a285da0e87e64ab802c4bf04b7c4da861",
        pointer: |lead, trail| {
            let lead_offset = if lead < 0xA0 { 0x81 } else { 0xC1 };
            let trail_offset = if trail < 0x7F { 0x40 } else { 0x41 };
            let in_range = matches!(trail, 0x40..=0x7E | 0x80..=0xFC);
            in_range.then(|| u32::from(lead - lead_offset) * 188 + u32::from(trail - trail_offset))
        },
        // JAPANESE.TXT, note 2b: Apple's 260 symbols in 0x8540 to 0x886D.
        // The standard has the NEC symbols there. Also, the standard maps
        // 0xFA40 to 0xFCFC to the IBM extensions. Apple's user-defined range
        // continues there.
        apple_range: |code| matches!(code, 0x8540..=0x886D | 0xFA40..=0xFCFC),
        // Section 13.3.1: "If pointer is in the range 8836 to 10715,
        // inclusive, return a code point whose value is 0xE000 − 8836 +
        // pointer." These are the codes 0xF040 to 0xF9FC. Apple's rule for
        // the user-defined range gives the same characters. The generator
        // uses Apple's rule only.
        rule: |pointer| {
            (8836..=10715)
                .contains(&pointer)
                .then(|| 0xE000 - 8836 + pointer)
        },
    },
    Case {
        encoding: Encoding::ChineseSimplified,
        index: "gb18030",
        identifier: "ff1c9a923b5d24f9761b3a2de2c0f07b395f9f6f36519508944de4f0415be81c",
        pointer: |lead, trail| {
            let trail_offset = if trail < 0x7F { 0x40 } else { 0x41 };
            let in_range = matches!(trail, 0x40..=0x7E | 0x80..=0xFE);
            in_range.then(|| u32::from(lead - 0x81) * 190 + u32::from(trail - trail_offset))
        },
        apple_range: |_| false,
        rule: |_| None,
    },
    Case {
        encoding: Encoding::ChineseTraditional,
        index: "big5",
        identifier: "8dfc771062e7be0810919082c2c06baa2236147909e0ecc235b1cb9ad782ac82",
        pointer: |lead, trail| {
            let trail_offset = if trail < 0x7F { 0x40 } else { 0x62 };
            let in_range = matches!(trail, 0x40..=0x7E | 0xA1..=0xFE);
            in_range.then(|| u32::from(lead - 0x81) * 157 + u32::from(trail - trail_offset))
        },
        apple_range: |_| false,
        rule: |_| None,
    },
    Case {
        encoding: Encoding::Korean,
        index: "euc-kr",
        identifier: "1d97134cbf187263585bc8f593ca4196654ed4c7a673f5672eaad4f5d9fdc4ba",
        pointer: |lead, trail| {
            (0x41..=0xFE)
                .contains(&trail)
                .then(|| u32::from(lead - 0x81) * 190 + u32::from(trail - 0x41))
        },
        // KOREAN.TXT: Apple's additions use the trail bytes 0x41 to 0xA0.
        // The standard has the Hangul syllables of Unified Hangul Code
        // there.
        apple_range: |code| (code & 0xFF) < 0xA1,
        rule: |_| None,
    },
];

/// The codes where Apple and the standard give different characters, as
/// `(code, Apple's code point, the code point of the standard)`.
///
/// Almost all of them are punctuation and signs. Apple uses the standard
/// character, and the standard uses the fullwidth form or a similar
/// character. For example, Apple gives CENT SIGN and the standard gives
/// FULLWIDTH CENT SIGN.
const DIFFERENT: &[(Encoding, u16, u32, u32)] = &[
    (Encoding::Japanese, 0x815C, 0x2014, 0x2015),
    (Encoding::Japanese, 0x8160, 0x301C, 0xFF5E),
    (Encoding::Japanese, 0x8161, 0x2016, 0x2225),
    (Encoding::Japanese, 0x817C, 0x2212, 0xFF0D),
    (Encoding::Japanese, 0x8191, 0x00A2, 0xFFE0),
    (Encoding::Japanese, 0x8192, 0x00A3, 0xFFE1),
    (Encoding::Japanese, 0x81CA, 0x00AC, 0xFFE2),
    (Encoding::ChineseSimplified, 0xA1AB, 0x301C, 0xFF5E),
    (Encoding::ChineseSimplified, 0xA1AD, 0x22EF, 0x2026),
    (Encoding::ChineseSimplified, 0xA1E9, 0x00A2, 0xFFE0),
    (Encoding::ChineseSimplified, 0xA1EA, 0x00A3, 0xFFE1),
    (Encoding::ChineseSimplified, 0xA3A4, 0x00A5, 0xFFE5),
    (Encoding::ChineseSimplified, 0xA3FE, 0x203E, 0xFFE3),
    (Encoding::ChineseTraditional, 0xA145, 0x00B7, 0x2027),
    (Encoding::ChineseTraditional, 0xA14B, 0x22EF, 0x2026),
    (Encoding::ChineseTraditional, 0xA1C2, 0x203E, 0x00AF),
    (Encoding::ChineseTraditional, 0xA1E3, 0x223C, 0xFF5E),
    (Encoding::ChineseTraditional, 0xA1F3, 0x2609, 0x2299),
    (Encoding::ChineseTraditional, 0xA241, 0xFF0F, 0x2215),
    (Encoding::ChineseTraditional, 0xA242, 0xFF3C, 0xFE68),
    (Encoding::ChineseTraditional, 0xA244, 0x00A5, 0xFFE5),
    (Encoding::ChineseTraditional, 0xA246, 0x00A2, 0xFFE0),
    (Encoding::ChineseTraditional, 0xA247, 0x00A3, 0xFFE1),
    (Encoding::Korean, 0xA1A9, 0x2013, 0x00AD),
    (Encoding::Korean, 0xA1AA, 0x2014, 0x2015),
    (Encoding::Korean, 0xA1AB, 0x2016, 0x2225),
    (Encoding::Korean, 0xA1AD, 0x301C, 0x223C),
    (Encoding::Korean, 0xA1CB, 0x00A2, 0xFFE0),
    (Encoding::Korean, 0xA1CC, 0x00A3, 0xFFE1),
    (Encoding::Korean, 0xA1CD, 0x00A5, 0xFFE5),
    (Encoding::Korean, 0xA1FE, 0x00AC, 0xFFE2),
    (Encoding::Korean, 0xA2A6, 0x02DC, 0xFF5E),
    (Encoding::Korean, 0xA2C1, 0x25C9, 0x2299),
    (Encoding::Korean, 0xA3FE, 0x203E, 0xFFE3),
];

/// The number of codes outside Apple's ranges that the standard does not
/// map, for each encoding. Mac OS Japanese has vertical forms at `0xEB41`
/// and after. Mac OS Korean has symbols in the empty cells of KS X 1001.
const APPLE_ONLY: [(Encoding, usize); 4] = [
    (Encoding::Japanese, 19),
    (Encoding::ChineseSimplified, 0),
    (Encoding::ChineseTraditional, 0),
    (Encoding::Korean, 47),
];

fn index_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("data/whatwg/index-{name}.txt"))
}

/// Gives the index file, or `None` if you did not download it.
fn index_source(name: &str) -> Option<String> {
    match std::fs::read_to_string(index_path(name)) {
        Ok(source) => Some(source),
        Err(_) => {
            eprintln!(
                "CJK index comparison stopped: {} does not exist. \
                 Do ./scripts/fetch-sources.sh to make these tests run.",
                index_path(name).display()
            );
            None
        }
    }
}

/// Gives the code point for each pointer in the index file.
fn index(source: &str) -> HashMap<u32, u32> {
    source
        .lines()
        .filter_map(|line| {
            let mut columns = line.split('#').next().unwrap().split_whitespace();
            let pointer = columns.next()?.parse().unwrap();
            let hex = columns.next()?.strip_prefix("0x").unwrap();
            Some((pointer, u32::from_str_radix(hex, 16).unwrap()))
        })
        .collect()
}

/// The result of a comparison for one encoding.
#[derive(Default)]
struct Comparison {
    agree: usize,
    different: Vec<(u16, u32, u32)>,
    apple_only: Vec<u16>,
}

fn compare(case: &Case, index: &HashMap<u32, u32>) -> Comparison {
    let mut result = Comparison::default();
    for lead in 0x81..=0xFEu8 {
        for trail in 0x40..=0xFEu8 {
            let code = u16::from_be_bytes([lead, trail]);
            let Ok(text) = case.encoding.decode_strict(&[lead, trail]) else {
                continue;
            };
            // Only two-byte codes. In these encodings, a lead byte alone
            // has no mapping.
            if case.encoding.decode_strict(&[lead]).is_ok() {
                continue;
            }
            let has_hint = text.chars().any(|c| ('\u{F860}'..='\u{F87F}').contains(&c));
            if (case.apple_range)(code) || has_hint {
                continue;
            }
            let mut chars = text.chars();
            let (Some(c), None) = (chars.next(), chars.next()) else {
                panic!(
                    "{}: {code:04X} gives a sequence with no hint",
                    case.encoding
                );
            };
            let standard = (case.pointer)(lead, trail)
                .and_then(|p| (case.rule)(p).or_else(|| index.get(&p).copied()));
            match standard {
                Some(standard) if standard == u32::from(c) => result.agree += 1,
                Some(standard) => result.different.push((code, u32::from(c), standard)),
                None => result.apple_only.push(code),
            }
        }
    }
    result
}

#[test]
fn index_files_are_the_revisions_we_examined() {
    for case in &CASES {
        let Some(source) = index_source(case.index) else {
            return;
        };
        assert!(
            source.contains(case.identifier),
            "the file index-{}.txt is a different issue. Examine the differences \
             again before you change its identifier",
            case.index
        );
    }
}

#[test]
fn apple_and_the_standard_differ_only_in_the_known_codes() {
    for case in &CASES {
        let Some(source) = index_source(case.index) else {
            return;
        };
        let result = compare(case, &index(&source));

        let expected: Vec<(u16, u32, u32)> = DIFFERENT
            .iter()
            .filter(|(e, ..)| *e == case.encoding)
            .map(|(_, code, apple, standard)| (*code, *apple, *standard))
            .collect();
        assert_eq!(result.different, expected, "{}", case.encoding);

        let apple_only = APPLE_ONLY
            .iter()
            .find(|(e, _)| *e == case.encoding)
            .unwrap()
            .1;
        assert_eq!(
            result.apple_only.len(),
            apple_only,
            "{}: {:04X?}",
            case.encoding,
            result.apple_only
        );

        // The comparison must examine almost all the codes. If not, a fault
        // in the pointer rules can hide the differences.
        assert!(
            result.agree > 6800,
            "{}: only {} codes agree",
            case.encoding,
            result.agree
        );
    }
}
