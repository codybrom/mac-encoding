//! Writes `src/tables.rs` again from Apple's mapping files.
//!
//! ```text
//! ./scripts/fetch-sources.sh        # downloads data/, checks the checksums
//! cargo run -p generate-tables      # rewrites src/tables.rs
//! cargo fmt && cargo test           # conformance tests now have data to check
//! ```
//!
//! This is a tool for development. It is not part of the build. The file
//! `src/tables.rs` is in the repository. Thus the crate builds without the
//! directory `data/` and without a build script. Use this tool only after
//! Apple changes a mapping file. Then commit the new `src/tables.rs` and the
//! new `SOURCES.lock` together.
//!
//! The repository does not contain Apple's mapping files. Each file has the
//! notice "all rights reserved" and gives no permission to supply the file to
//! other persons. Thus the repository keeps only the mappings. A mapping
//! tells you which byte shows which character. `SOURCES.lock` gives the
//! address and the checksum of each mapping file. Thus you can check each
//! file, but the repository does not supply it.
//!
//! # The format of a mapping file
//!
//! Each line has this form: `<code>\t<mapping>\t# comment`. A `#` character
//! starts a comment at any position. A `+` character joins the items in the
//! first column and in the second column:
//!
//! ```text
//! 0xB9        0x03C0                  # GREEK SMALL LETTER PI
//! 0xE8+0xE9   0x094D+0x200D           # VIRAMA + ZWJ, a two-byte code
//! 0xE2        0x00AE+0xF87F           # REGISTERED SIGN, sans serif variant
//! 0x2B        <LR>+0x002B             # PLUS SIGN, left-right context
//! 0x81                                # no mapping at all
//! ```
//!
//! A `<LR>` tag or an `<RL>` tag gives the direction of a character. Mac OS
//! Arabic, Farsi, and Hebrew have these tags. The tags are the reason that
//! more than one byte in those three tables has the same code point. This
//! tool removes the tag and keeps only the fact that the table has tags.
//! `Encoding::is_directional` gives you that fact.
//!
//! Apple does not include the bytes `0x00` to `0x1F` and the byte `0x7F`. The
//! mapping files say that this obeys "the conventions of the standard UTC
//! mapping tables". These bytes are the C0 control characters and DELETE.
//! Each of them gives the character with the same value. Thus this tool adds
//! them.
//!
//! # The format of the tables
//!
//! The four CJK tables have approximately 38,000 mappings. Thus each mapping
//! uses a `u16` and not a pointer. Refer to `Table` in `src/lib.rs`:
//!
//! - A decoder value is a code point in the BMP. A value in the surrogate
//!   range is not a code point. `0xD800 + n` is entry `n` of the list of
//!   texts with more than one code point. `0xDFFF` shows no mapping.
//! - A code is one byte (`0x00` to `0xFF`), or a lead byte and a trail byte
//!   (`lead << 8 | trail`). No lead byte is `0x00`. Thus the two forms are
//!   different.
//!
//! No mapping file has a code point outside the BMP. This tool stops if a
//! file has one.
//!
//! # Variants from before Mac OS 8.5 and Mac OS 9
//!
//! Apple changed some encodings for the euro sign. The notes in the mapping
//! files give the old mappings, and `TextCommon.h` gives a `TextEncoding`
//! number to each old variant. Apple publishes no mapping file for them.
//! Thus each variant in [`ENCODINGS`] is the current mapping file with the
//! changes that its notes give. Refer to `Spec::changes`.
//!
//! # Decomposed text
//!
//! Unicode can write `é` as one code point, U+00E9, or as two, `e` and
//! U+0301 COMBINING ACUTE ACCENT. The two forms are "canonically
//! equivalent". HFS+ keeps file names in the decomposed form. Apple's
//! mapping files give only one form for each character. Thus the encoder
//! also gets these forms of each mapping:
//!
//! - the full canonical decomposition (NFD),
//! - the decomposition of one step, for example U+03CA U+0301 for U+0390.
//!
//! Each form has two code points or more. A code point with a decomposition
//! of one code point, for example U+2126 OHM SIGN, does not get a form. A
//! mapping to such a code point also does not give forms. For example, Mac
//! OS Japanese maps `0x81F0` to U+212B ANGSTROM SIGN. Its decomposition is
//! `A` and U+030A, but that text does not encode to `0x81F0`. Apple's
//! CoreFoundation obeys the same rules.
//!
//! The tool adds a form only if the encoder cannot encode it with the
//! mappings of the file. Thus text that the decoder writes always encodes to
//! the same bytes as before. The decoder does not use these forms.
//!
//! The decompositions come from `UnicodeData.txt`. That file gives no
//! decomposition for a Hangul syllable. Thus the tool adds no forms for
//! Hangul, and the encoder composes Hangul when it runs. `compose_hangul` in
//! `src/codec.rs` gives the reason.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

/// The decoder value that shows no mapping. Refer to `UNMAPPED` in
/// `src/lib.rs`.
const UNMAPPED: u16 = 0xDFFF;
/// The decoder value for entry 0 of the list of texts with more than one
/// code point. Refer to `SEQ_BASE` in `src/lib.rs`.
const SEQ_BASE: u16 = 0xD800;
/// The row value that shows a byte with no row. Refer to `NO_ROW` in
/// `src/lib.rs`.
const NO_ROW: u8 = 0xFF;

/// The identity of one encoding: its mapping file and its names.
struct Spec {
    /// The name of the mapping file in `data/apple/`, without `.TXT`.
    stem: &'static str,
    /// The name of the Rust enum item to write.
    variant: &'static str,
    /// Apple's name for the encoding.
    apple_name: &'static str,
    /// The name in the standard, if the standard has one.
    whatwg_name: Option<&'static str>,
    /// The labels in the standard for this encoding.
    labels: &'static [&'static str],
    /// The ranges of lead bytes, from the notes in the mapping file. Only
    /// the four CJK encodings have lead bytes.
    ///
    /// A lead byte has no meaning alone. It starts a two-byte code. The
    /// range includes the lead bytes of codes that the file does not give,
    /// for example a user-defined range. Thus the decoder knows that such a
    /// code has two bytes, and it gives one error for the two bytes.
    ///
    /// The Indic encodings also have two-byte codes. But each byte in those
    /// codes also has a one-byte mapping. Thus they have no lead bytes.
    leads: &'static [(u8, u8)],
    /// True if the encoding maps the Shift-JIS user-defined range. Only Mac
    /// OS Japanese does this. Refer to [`user_defined`].
    user_defined: bool,
    /// The charset name that Apple's CoreFoundation gives, for example
    /// `x-mac-japanese`. `CFStringConvertEncodingToIANACharSetName` gives
    /// this name. The source is `__CFCanonicalNameList` in
    /// `CFStringEncodingDatabase.c`: CoreFoundation writes `x-mac-` and then
    /// the name from that list. Mac OS Roman is `macintosh`. CoreFoundation
    /// has no name for Mac OS Keyboard.
    charset: Option<&'static str>,
    /// Apple's `TextEncoding` number, for example `kTextEncodingMacJapanese`
    /// (1). The source is `TextCommon.h` in CarbonCore. CoreFoundation uses
    /// the same numbers for `CFStringEncoding`. For a script encoding, the
    /// number is the script code. The other encodings have numbers from 33.
    text_encoding: u32,
    /// Changes to the mapping file, for an old variant. Each item is a byte
    /// and its old character, or `None` if the byte had no character.
    changes: &'static [(u8, Option<char>)],
}

/// The encodings to write, in Apple's sequence.
///
/// The standard has only two of them. Mac OS Roman is `macintosh` and Mac OS
/// Cyrillic is `x-mac-cyrillic`. The label `x-mac-ukrainian` also gives
/// `x-mac-cyrillic`, which agrees with Apple. The mapping file `UKRAINE.TXT`
/// says that Mac OS 9 put the Ukrainian characters into Mac OS Cyrillic.
/// The other encodings have no name in the standard. You can find them by
/// their identifier only.
///
/// The lead ranges come from the section "Notes on Mac OS ..." in each CJK
/// mapping file.
const ENCODINGS: &[Spec] = &[
    spec("ARABIC", "Arabic", "Mac OS Arabic", Some("x-mac-arabic"), 4),
    spec(
        "CELTIC",
        "Celtic",
        "Mac OS Celtic",
        Some("x-mac-celtic"),
        39,
    ),
    spec(
        "CENTEURO",
        "CentralEuropean",
        "Mac OS Central European",
        Some("x-mac-centraleurroman"),
        29,
    ),
    Spec {
        leads: &[(0xA1, 0xFC)],
        ..spec(
            "CHINSIMP",
            "ChineseSimplified",
            "Mac OS Chinese Simplified",
            Some("x-mac-simp-chinese"),
            25,
        )
    },
    Spec {
        leads: &[(0xA1, 0xFC)],
        ..spec(
            "CHINTRAD",
            "ChineseTraditional",
            "Mac OS Chinese Traditional",
            Some("x-mac-trad-chinese"),
            2,
        )
    },
    spec(
        "CROATIAN",
        "Croatian",
        "Mac OS Croatian",
        Some("x-mac-croatian"),
        36,
    ),
    // CROATIAN.TXT: "Before Mac OS 8.5, code point 0xDB was CURRENCY SIGN".
    // kMacCroatianCurrencySignVariant (1).
    Spec {
        changes: &[(0xDB, Some('\u{A4}'))],
        ..spec(
            "CROATIAN",
            "CroatianCurrencySign",
            "Mac OS Croatian, currency sign variant",
            None,
            0x1_0024,
        )
    },
    Spec {
        whatwg_name: Some("x-mac-cyrillic"),
        labels: &["x-mac-cyrillic", "x-mac-ukrainian"],
        ..spec(
            "CYRILLIC",
            "Cyrillic",
            "Mac OS Cyrillic",
            Some("x-mac-cyrillic"),
            7,
        )
    },
    // CYRILLIC.TXT: "The Cyrillic currency sign variant (used for localized
    // Russian and Bulgarian systems)". kMacCyrillicCurrSignStdVariant (1).
    Spec {
        changes: &[
            (0xA2, Some('\u{A2}')),
            (0xB6, Some('\u{2202}')),
            (0xFF, Some('\u{A4}')),
        ],
        ..spec(
            "CYRILLIC",
            "CyrillicCurrencySign",
            "Mac OS Cyrillic, currency sign variant",
            None,
            0x1_0007,
        )
    },
    // CYRILLIC.TXT: "The Ukrainian currency sign variant (used for localized
    // Ukrainian systems and the pre-9.0 Cyrillic Language Kit)".
    // kMacCyrillicCurrSignUkrVariant (2).
    Spec {
        changes: &[(0xFF, Some('\u{A4}'))],
        ..spec(
            "CYRILLIC",
            "UkrainianCurrencySign",
            "Mac OS Cyrillic, Ukrainian currency sign variant",
            None,
            0x2_0007,
        )
    },
    spec(
        "DEVANAGA",
        "Devanagari",
        "Mac OS Devanagari",
        Some("x-mac-devanagari"),
        9,
    ),
    spec(
        "DINGBATS",
        "Dingbats",
        "Mac OS Dingbats",
        Some("x-mac-dingbats"),
        34,
    ),
    spec("FARSI", "Farsi", "Mac OS Farsi", Some("x-mac-farsi"), 0x8C),
    spec(
        "GAELIC",
        "Gaelic",
        "Mac OS Gaelic",
        Some("x-mac-gaelic"),
        40,
    ),
    spec("GREEK", "Greek", "Mac OS Greek", Some("x-mac-greek"), 6),
    // GREEK.TXT: "Before Mac OS 9.2.2, code point 0x9C was SOFT HYPHEN
    // (U+00AD), and code point 0xFF was undefined."
    // kMacGreekNoEuroSignVariant (1).
    Spec {
        changes: &[(0x9C, Some('\u{AD}')), (0xFF, None)],
        ..spec(
            "GREEK",
            "GreekNoEuroSign",
            "Mac OS Greek, no euro sign variant",
            None,
            0x1_0006,
        )
    },
    spec(
        "GUJARATI",
        "Gujarati",
        "Mac OS Gujarati",
        Some("x-mac-gujarati"),
        11,
    ),
    spec(
        "GURMUKHI",
        "Gurmukhi",
        "Mac OS Gurmukhi",
        Some("x-mac-gurmukhi"),
        10,
    ),
    spec("HEBREW", "Hebrew", "Mac OS Hebrew", Some("x-mac-hebrew"), 5),
    spec(
        "ICELAND",
        "Icelandic",
        "Mac OS Icelandic",
        Some("x-mac-icelandic"),
        37,
    ),
    // ICELAND.TXT: "Before Mac OS 8.5, code point 0xDB was CURRENCY SIGN".
    // kMacIcelandicStdCurrSignVariant (2). Variant 3 is for TrueType fonts.
    // It is a font variant, and this crate has no font variants.
    Spec {
        changes: &[(0xDB, Some('\u{A4}'))],
        ..spec(
            "ICELAND",
            "IcelandicCurrencySign",
            "Mac OS Icelandic, currency sign variant",
            None,
            0x2_0025,
        )
    },
    spec("INUIT", "Inuit", "Mac OS Inuit", Some("x-mac-inuit"), 0xEC),
    Spec {
        leads: &[(0x81, 0x9F), (0xE0, 0xFC)],
        user_defined: true,
        ..spec(
            "JAPANESE",
            "Japanese",
            "Mac OS Japanese",
            Some("x-mac-japanese"),
            1,
        )
    },
    spec("KEYBOARD", "Keyboard", "Mac OS Keyboard", None, 41),
    Spec {
        leads: &[(0xA1, 0xFE)],
        ..spec("KOREAN", "Korean", "Mac OS Korean", Some("x-mac-korean"), 3)
    },
    Spec {
        whatwg_name: Some("macintosh"),
        labels: &["csmacintosh", "mac", "macintosh", "x-mac-roman"],
        ..spec("ROMAN", "Roman", "Mac OS Roman", Some("macintosh"), 0)
    },
    // ROMAN.TXT: "Before Mac OS 8.5, code point 0xDB was CURRENCY SIGN".
    // kMacRomanCurrencySignVariant (1).
    Spec {
        changes: &[(0xDB, Some('\u{A4}'))],
        ..spec(
            "ROMAN",
            "RomanCurrencySign",
            "Mac OS Roman, currency sign variant",
            None,
            0x1_0000,
        )
    },
    spec(
        "ROMANIAN",
        "Romanian",
        "Mac OS Romanian",
        Some("x-mac-romanian"),
        38,
    ),
    // ROMANIAN.TXT: "Before Mac OS 8.5, code point 0xDB was CURRENCY SIGN".
    // kMacRomanianCurrencySignVariant (1).
    Spec {
        changes: &[(0xDB, Some('\u{A4}'))],
        ..spec(
            "ROMANIAN",
            "RomanianCurrencySign",
            "Mac OS Romanian, currency sign variant",
            None,
            0x1_0026,
        )
    },
    spec(
        "SYMBOL",
        "Symbol",
        "Mac OS Symbol",
        Some("x-mac-symbol"),
        33,
    ),
    spec("THAI", "Thai", "Mac OS Thai", Some("x-mac-thai"), 21),
    spec(
        "TURKISH",
        "Turkish",
        "Mac OS Turkish",
        Some("x-mac-turkish"),
        35,
    ),
];

/// Makes an encoding that has no name in the standard.
const fn spec(
    stem: &'static str,
    variant: &'static str,
    apple_name: &'static str,
    charset: Option<&'static str>,
    text_encoding: u32,
) -> Spec {
    Spec {
        stem,
        variant,
        apple_name,
        charset,
        text_encoding,
        whatwg_name: None,
        labels: &[],
        leads: &[],
        user_defined: false,
        changes: &[],
    }
}

/// Gives the mappings for the Shift-JIS user-defined range.
///
/// `JAPANESE.TXT` does not list these codes. Its note "Mapping the
/// user-defined range" gives a rule: the codes `0xF040` to `0xFCFC` map to
/// the private use characters U+E000 to U+E98B, in sequence. Each lead byte
/// from `0xF0` to `0xFC` has 188 trail bytes, `0x40` to `0x7E` and `0x80` to
/// `0xFC`.
fn user_defined() -> Vec<Mapping> {
    let trails = (0x40..=0x7Eu8).chain(0x80..=0xFC);
    let codes = (0xF0..=0xFCu8).flat_map(|lead| trails.clone().map(move |trail| vec![lead, trail]));
    let out: Vec<Mapping> = codes
        .zip(0xE000u32..)
        .map(|(code, value)| Mapping {
            code,
            text: char::from_u32(value).unwrap().to_string(),
            directional: false,
        })
        .collect();
    assert_eq!(
        out.last().unwrap().text,
        "\u{E98B}",
        "the user-defined range must end at U+E98B, as Apple's note says"
    );
    out
}

/// One line after the parser reads it: the bytes and the code points.
struct Mapping {
    code: Vec<u8>,
    text: String,
    /// True if the mapping had a `<LR>` tag or an `<RL>` tag.
    directional: bool,
}

fn parse(source: &str, file: &str) -> Vec<Mapping> {
    let mut out = Vec::new();
    for (lineno, raw) in source.lines().enumerate() {
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let mut columns = line.split_whitespace();
        let code_column = columns.next().unwrap();
        // A line with no second column shows a byte with no mapping.
        let Some(mut mapping_column) = columns.next() else {
            continue;
        };

        let mut directional = false;
        if mapping_column.starts_with('<') {
            directional = true;
            match mapping_column.split_once('+') {
                Some((_tag, rest)) => mapping_column = rest,
                // A tag with no code point after it is not a mapping.
                None => continue,
            }
        }

        let code: Vec<u8> = code_column
            .split('+')
            .map(|b| {
                let hex = b.strip_prefix("0x").unwrap_or_else(|| {
                    panic!("{file}:{}: byte {b:?} is not 0x-prefixed", lineno + 1)
                });
                // A CJK mapping file writes a two-byte code as `0x8140`.
                let value = u32::from_str_radix(hex, 16)
                    .unwrap_or_else(|e| panic!("{file}:{}: byte {b:?}: {e}", lineno + 1));
                assert!(
                    hex.len() % 2 == 0,
                    "{file}:{}: odd-width code {b:?}",
                    lineno + 1
                );
                (0..hex.len() / 2)
                    .rev()
                    .map(move |i| (value >> (i * 8)) as u8)
                    .collect::<Vec<u8>>()
            })
            .fold(Vec::new(), |mut acc, bytes| {
                acc.extend(bytes);
                acc
            });

        let text: String = mapping_column
            .split('+')
            .map(|c| {
                let hex = c.strip_prefix("0x").unwrap_or_else(|| {
                    panic!("{file}:{}: scalar {c:?} is not 0x-prefixed", lineno + 1)
                });
                let value = u32::from_str_radix(hex, 16)
                    .unwrap_or_else(|e| panic!("{file}:{}: scalar {c:?}: {e}", lineno + 1));
                char::from_u32(value).unwrap_or_else(|| {
                    panic!("{file}:{}: U+{value:04X} is not a scalar", lineno + 1)
                })
            })
            .collect();

        out.push(Mapping {
            code,
            text,
            directional,
        });
    }
    out
}

/// Changes a code to the `u16` form: one byte, or `lead << 8 | trail`.
fn code_value(stem: &str, code: &[u8]) -> u16 {
    match *code {
        [b] => u16::from(b),
        [lead, trail] => {
            // If the lead byte is 0x00, the value is the same as a one-byte
            // code.
            assert_ne!(lead, 0, "{stem}: a two-byte code cannot start with 0x00");
            u16::from_be_bytes([lead, trail])
        }
        ref other => panic!("{stem}: unsupported {}-byte code", other.len()),
    }
}

/// Changes a code point to the `u16` form of a decoder value.
fn bmp_value(stem: &str, c: char) -> u16 {
    u16::try_from(u32::from(c))
        .unwrap_or_else(|_| panic!("{stem}: U+{:04X} is not in the BMP", u32::from(c)))
}

/// Writes a list of `u16` values, 16 on each line. `#[rustfmt::skip]` keeps
/// this format.
fn write_u16s(out: &mut String, indent: &str, values: &[u16]) {
    for line in values.chunks(16) {
        out.push_str(indent);
        let items: Vec<String> = line.iter().map(|v| format!("0x{v:04X},")).collect();
        out.push_str(&items.join(" "));
        out.push('\n');
    }
}

/// Writes `text` as a Rust literal: a char literal for one character, or a
/// string literal for more than one.
///
/// A character with no visible form alone becomes an escape. Refer to
/// [`Ucd::is_hidden`]. The function does not use `{:?}`, because the
/// escapes of `{:?}` come from the Unicode version of the toolchain. With
/// `{:?}`, two toolchains write different tables from the same files.
fn literal(ucd: &Ucd, text: &str) -> String {
    let mut chars = text.chars();
    let quote = match (chars.next(), chars.next()) {
        (Some(_), None) => '\'',
        _ => '"',
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\0' => out.push_str("\\0"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\\' => out.push_str("\\\\"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if ucd.is_hidden(c) => write!(out, "\\u{{{:x}}}", u32::from(c)).unwrap(),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// The values of one table, as the crate reads them. [`build_table`] makes
/// them from a mapping file. The `emit_*` functions write them as Rust. Thus
/// the knowledge of the table format is in one function, and the Rust syntax
/// is in the others.
struct BuiltTable {
    /// The name of the static, for example `ROMAN`.
    name: String,
    /// The `cfg` attribute for the static, or an empty text.
    cfg: &'static str,
    directional: bool,
    lossy: bool,
    complete: bool,
    /// The decoder value and the text of each byte. An empty text shows a
    /// byte with no mapping.
    dec1: Vec<(u16, String)>,
    /// The texts with more than one code point, in text sequence, and the
    /// code of each.
    seqs: Vec<(String, u16)>,
    /// The length in bytes of the longest text in `seqs`, or 0.
    seq_max: usize,
    /// The first code point of the texts in `seqs`, with the position of its
    /// first text.
    seq_index: Vec<(u16, u16)>,
    /// The code point, the code, and the text of each mapping with one code
    /// point, in code point sequence.
    enc1: Vec<(u16, u16, String)>,
    /// The two-byte codes, if the encoding has them.
    grid: Option<Grid>,
    /// The number of decomposed forms that the generator added.
    added_count: usize,
}

/// The two-byte codes of one table. Refer to `Dec2` in `src/lib.rs`.
struct Grid {
    trail_min: u8,
    trail_count: u8,
    rows: [u8; 256],
    /// Each row byte, with the decoder value of each column.
    cells: Vec<(u8, Vec<u16>)>,
}

/// Builds the table of one encoding from its mappings.
fn build_table(spec: &Spec, ucd: &Ucd, mut mappings: Vec<Mapping>) -> BuiltTable {
    let Spec {
        stem,
        variant,
        leads,
        user_defined: has_user_defined,
        changes,
        ..
    } = spec;
    // The CJK tables are large. The feature `cjk` controls them. Thus a
    // program that does not use them does not include them.
    let cfg = if leads.is_empty() {
        ""
    } else {
        "#[cfg(feature = \"cjk\")]\n"
    };
    if *has_user_defined {
        mappings.extend(user_defined());
    }
    apply_changes(&mut mappings, variant, changes);
    // A variant uses the file of its encoding. Thus its static must have a
    // different name.
    let name = if changes.is_empty() {
        (*stem).to_string()
    } else {
        variant_id(variant).to_uppercase().replace('-', "_")
    };

    // For the decoder: the text for each one-byte code and for each
    // two-byte code. An empty text shows a code with no mapping. A mapping
    // cannot give an empty text, because each mapping has one code point or
    // more.
    let mut dec1 = vec![String::new(); 256];
    let mut dec2: BTreeMap<(u8, u8), String> = BTreeMap::new();

    // For the encoder: the opposite direction. The bytes are in sequence
    // from the lowest. Thus the lowest byte wins if more than one byte gives
    // the same text. This is how the tables with directions give one byte
    // again.
    let mut enc: BTreeMap<String, u16> = BTreeMap::new();
    let mut directional = false;
    // The text that more than one code gives. The encoder cannot know which
    // code made this text. Thus those bytes are not correct after the two
    // operations.
    let mut collisions: BTreeMap<String, usize> = BTreeMap::new();

    for m in &mappings {
        directional |= m.directional;
        *collisions.entry(m.text.clone()).or_default() += 1;
        match m.code[..] {
            [b] => {
                if dec1[b as usize].is_empty() {
                    dec1[b as usize] = m.text.clone();
                }
            }
            [lead, trail] => {
                let old = dec2.insert((lead, trail), m.text.clone());
                assert!(
                    old.is_none(),
                    "{stem}: two mappings for {lead:02X}{trail:02X}"
                );
            }
            ref other => panic!("{stem}: unsupported {}-byte code", other.len()),
        }
        enc.entry(m.text.clone())
            .or_insert_with(|| code_value(stem, &m.code));
    }

    // Add the C0 control characters and DELETE that Apple does not include.
    // Add them only where the mapping file gives no mapping. The mapping file
    // must always win.
    //
    // Mac OS Keyboard gives key symbols to 22 of these bytes. For example,
    // byte 0x02 is U+21E5 LEFTWARDS ARROW TO BAR. That font has no byte for
    // the control character itself. Thus the encoder must not get an entry
    // for it. Without this rule, the text U+0002 encodes to byte 0x02, and
    // that byte decodes to U+21E5.
    for byte in (0x00..=0x1Fu8).chain(std::iter::once(0x7F)) {
        if !dec1[byte as usize].is_empty() {
            continue;
        }
        let control = char::from(byte).to_string();
        dec1[byte as usize] = control.clone();
        enc.entry(control).or_insert(u16::from(byte));
    }

    // The decomposed forms. They are only for the encoder. Refer to
    // "Decomposed text" at the top of this file.
    let added = equivalent_forms(ucd, &enc);
    let added_count = added.len();
    enc.extend(added);

    // A text with more than one code point goes into one list, in text
    // sequence. The decoder finds the text by its position in the list. The
    // encoder does a binary search on the list. Each such text is also in
    // `enc`, because each mapping goes into `enc`.
    let seqs: Vec<(String, u16)> = enc
        .iter()
        .filter(|(text, _)| text.chars().nth(1).is_some())
        .map(|(text, code)| (text.clone(), *code))
        .collect();
    assert!(
        seqs.len() < usize::from(UNMAPPED - SEQ_BASE),
        "{stem}: too many texts with more than one code point"
    );
    let value = |text: &str| -> u16 {
        if text.is_empty() {
            return UNMAPPED;
        }
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => bmp_value(stem, c),
            _ => {
                let index = seqs
                    .binary_search_by(|(t, _)| t.as_str().cmp(text))
                    .unwrap();
                SEQ_BASE + u16::try_from(index).unwrap()
            }
        }
    };

    // An `Encoder` for input in parts keeps text that can start a longer
    // sequence. For this, it must know the length of the longest sequence.
    let seq_max = seqs.iter().map(|(text, _)| text.len()).max().unwrap_or(0);

    // The first code point of each text in `seqs`, and the position of its
    // first text. The list is in text sequence. Thus the texts with the same
    // first code point are adjacent.
    let mut seq_index: Vec<(u16, u16)> = Vec::new();
    for (i, (text, _)) in seqs.iter().enumerate() {
        let first = bmp_value(stem, text.chars().next().unwrap());
        if !matches!(seq_index.last(), Some((c, _)) if *c == first) {
            seq_index.push((first, u16::try_from(i).unwrap()));
        }
    }

    // A mapping with one code point goes into a list for a binary search.
    let enc1: Vec<(u16, u16, String)> = enc
        .iter()
        .filter_map(|(text, code)| {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Some((bmp_value(stem, c), *code, text.clone())),
                _ => None,
            }
        })
        .collect();

    // The rows of the two-byte grid. A byte gets a row if a two-byte code
    // starts with it, or if it is a lead byte.
    let mut lead_set: BTreeSet<u8> = BTreeSet::new();
    for (first, last) in *leads {
        lead_set.extend(*first..=*last);
    }
    for byte in &lead_set {
        assert!(
            dec1[*byte as usize].is_empty(),
            "{stem}: lead byte {byte:#04X} also has a one-byte mapping"
        );
    }
    for (lead, _) in dec2.keys() {
        assert!(
            lead_set.contains(lead) || !dec1[*lead as usize].is_empty(),
            "{stem}: byte {lead:#04X} starts a two-byte code. It is not in the lead \
             ranges and it has no one-byte mapping. Correct the lead ranges."
        );
    }
    let row_bytes: BTreeSet<u8> = lead_set
        .iter()
        .copied()
        .chain(dec2.keys().map(|(lead, _)| *lead))
        .collect();
    assert!(
        row_bytes.len() < usize::from(NO_ROW),
        "{stem}: too many rows"
    );

    // The grid has a row for each byte in `row_bytes`, and a column for each
    // trail byte from the lowest to the highest.
    let grid = (!row_bytes.is_empty()).then(|| {
        let trail_min = dec2.keys().map(|(_, t)| *t).min().unwrap();
        let trail_max = dec2.keys().map(|(_, t)| *t).max().unwrap();
        let mut rows = [NO_ROW; 256];
        for (row, byte) in row_bytes.iter().enumerate() {
            rows[*byte as usize] = u8::try_from(row).unwrap();
        }
        let cells = row_bytes
            .iter()
            .map(|byte| {
                let row = (trail_min..=trail_max)
                    .map(|trail| dec2.get(&(*byte, trail)).map_or(UNMAPPED, |t| value(t)))
                    .collect();
                (*byte, row)
            })
            .collect();
        Grid {
            trail_min,
            trail_count: trail_max - trail_min + 1,
            rows,
            cells,
        }
    });

    BuiltTable {
        name,
        cfg,
        directional,
        lossy: collisions.values().any(|n| *n > 1),
        // `Encoding::defines_every_byte` reads this value. The generator knows
        // the value when it writes the table. Thus the crate does not examine
        // 256 entries at each call.
        complete: dec1.iter().all(|text| !text.is_empty()),
        dec1: dec1
            .iter()
            .map(|text| (value(text), text.clone()))
            .collect(),
        seqs,
        seq_max,
        seq_index,
        enc1,
        grid,
        added_count,
    }
}

/// Writes the static `Table` of one encoding, and its `Dec2` if it has one.
fn emit_table(out: &mut String, ucd: &Ucd, spec: &Spec, table: &BuiltTable) {
    let Spec {
        variant,
        apple_name,
        whatwg_name,
        labels,
        charset,
        text_encoding,
        ..
    } = spec;
    let BuiltTable { name, cfg, .. } = table;
    writeln!(out, "{cfg}pub(crate) static {name}: Table = Table {{").unwrap();
    writeln!(out, "    id: {:?},", variant_id(variant)).unwrap();
    writeln!(out, "    apple_name: {apple_name:?},").unwrap();
    match whatwg_name {
        Some(n) => writeln!(out, "    whatwg_name: Some({n:?}),").unwrap(),
        None => writeln!(out, "    whatwg_name: None,").unwrap(),
    }
    writeln!(out, "    labels: &{labels:?},").unwrap();
    match charset {
        Some(n) => writeln!(out, "    charset: Some({n:?}),").unwrap(),
        None => writeln!(out, "    charset: None,").unwrap(),
    }
    // `TextCommon.h` writes the numbers below 0x80 in base ten.
    if *text_encoding < 0x80 {
        writeln!(out, "    text_encoding: {text_encoding},").unwrap();
    } else {
        writeln!(out, "    text_encoding: {text_encoding:#04X},").unwrap();
    }
    writeln!(out, "    directional: {},", table.directional).unwrap();
    writeln!(out, "    lossy: {},", table.lossy).unwrap();
    writeln!(out, "    complete: {},", table.complete).unwrap();

    out.push_str("    dec1: &[\n");
    for (byte, (value, text)) in table.dec1.iter().enumerate() {
        let shown = if text.is_empty() {
            "no mapping".to_string()
        } else {
            literal(ucd, text)
        };
        writeln!(out, "        0x{value:04X}, // 0x{byte:02X} {shown}").unwrap();
    }
    out.push_str("    ],\n");

    if table.grid.is_some() {
        writeln!(out, "    dec2: Some(&{name}_DEC2),").unwrap();
    } else {
        out.push_str("    dec2: None,\n");
    }

    writeln!(out, "    seq_max: {},", table.seq_max).unwrap();
    out.push_str("    seqs: &[\n");
    for (text, code) in &table.seqs {
        writeln!(out, "        ({}, 0x{code:02X}),", literal(ucd, text)).unwrap();
    }
    out.push_str("    ],\n");

    out.push_str("    seq_index: &[\n");
    for line in table.seq_index.chunks(6) {
        let items: Vec<String> = line
            .iter()
            .map(|(c, i)| format!("(0x{c:04X}, {i}),"))
            .collect();
        writeln!(out, "        {}", items.join(" ")).unwrap();
    }
    out.push_str("    ],\n");

    out.push_str("    enc1: &[\n");
    for (c, code, text) in &table.enc1 {
        writeln!(
            out,
            "        (0x{c:04X}, 0x{code:02X}), // {}",
            literal(ucd, text)
        )
        .unwrap();
    }
    out.push_str("    ],\n};\n\n");

    if let Some(grid) = &table.grid {
        writeln!(
            out,
            "/// The two-byte codes of {apple_name}.\n{cfg}#[rustfmt::skip]\n\
             static {name}_DEC2: Dec2 = Dec2 {{"
        )
        .unwrap();
        writeln!(out, "    trail_min: 0x{:02X},", grid.trail_min).unwrap();
        writeln!(out, "    trail_count: {},", grid.trail_count).unwrap();
        out.push_str("    rows: [\n");
        for (i, line) in grid.rows.chunks(16).enumerate() {
            let items: Vec<String> = line.iter().map(|r| format!("0x{r:02X},")).collect();
            writeln!(out, "        {} // 0x{:X}0", items.join(" "), i).unwrap();
        }
        out.push_str("    ],\n    grid: &[\n");
        for (byte, cells) in &grid.cells {
            writeln!(
                out,
                "        // Lead byte 0x{byte:02X}, trail bytes from 0x{:02X}",
                grid.trail_min
            )
            .unwrap();
            write_u16s(out, "        ", cells);
        }
        out.push_str("    ],\n};\n\n");
    }
}

/// Writes `Encoding::table`, the list `ALL`, and the enum `Encoding`.
fn emit_encodings(out: &mut String, tables: &[(&Spec, BuiltTable)]) {
    out.push_str("impl Encoding {\n    /// Gives the table for this encoding.\n");
    out.push_str("    pub(crate) fn table(self) -> &'static Table {\n        match self {\n");
    for (spec, table) in tables {
        writeln!(
            out,
            "            {}Encoding::{} => &{},",
            table.cfg, spec.variant, table.name
        )
        .unwrap();
    }
    out.push_str("        }\n    }\n}\n\n");

    out.push_str(
        "/// All the encodings in this crate, in Apple's sequence.\npub const ALL: &[Encoding] = &[\n",
    );
    for (spec, table) in tables {
        writeln!(out, "    {}Encoding::{},", table.cfg, spec.variant).unwrap();
    }
    out.push_str("];\n\n");

    out.push_str("/// The encodings. The generator writes this list and the tables together,\n/// so the two always agree.\n");
    out.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]\n#[non_exhaustive]\npub enum Encoding {\n");
    for (spec, table) in tables {
        writeln!(out, "    /// {}.", spec.apple_name).unwrap();
        if !table.cfg.is_empty() {
            out.push_str(
                "    ///\n    /// This encoding is available only with the feature `cjk`. The feature is on by default.\n",
            );
        }
        writeln!(out, "    {}{},", table.cfg, spec.variant).unwrap();
    }
    out.push_str("}\n");
}

fn main() {
    // This crate lives at <root>/tools/generate-tables.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the generator must sit two directories below the repository root");
    let ucd = Ucd::load(&root.join("data/unicode/UnicodeData.txt"));

    let tables: Vec<(&Spec, BuiltTable)> = ENCODINGS
        .iter()
        .map(|spec| {
            let path = root.join("data/apple").join(format!("{}.TXT", spec.stem));
            let source = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                panic!(
                    "cannot read {}: {e}\nDo ./scripts/fetch-sources.sh first.",
                    path.display()
                )
            });
            let table = build_table(spec, &ucd, parse(&source, spec.stem));
            println!(
                "{}: {} decomposed forms for the encoder",
                table.name, table.added_count
            );
            (spec, table)
        })
        .collect();

    let mut generated = String::new();
    generated.push_str(
        "//! The tables for all the encodings.\n\
         //!\n\
         //! @generated. The command `cargo run -p generate-tables` writes this\n\
         //! file from Apple's mapping files. Do not change this file. Change\n\
         //! the generator, then write this file again.\n\
         //!\n\
         //! Each table tells you, for one encoding, which byte shows which\n\
         //! character. `SOURCES.lock` gives the address and the checksum of\n\
         //! each mapping file. `Table` in `src/lib.rs` gives the format.\n\n\
         use crate::{Dec2, Table};\n\n",
    );
    for (spec, table) in &tables {
        emit_table(&mut generated, &ucd, spec, table);
    }
    emit_encodings(&mut generated, &tables);

    let out = root.join("src/tables.rs");
    std::fs::write(&out, generated).unwrap();
    println!("wrote {}", out.display());
    println!("now do `cargo fmt` and `cargo test` to check the result");
}

/// `CentralEuropean` -> `central-european`.
fn variant_id(variant: &str) -> String {
    let mut id = String::new();
    for (i, c) in variant.char_indices() {
        if c.is_uppercase() && i != 0 {
            id.push('-');
        }
        id.extend(c.to_lowercase());
    }
    id
}

/// Makes the changes of an old variant. Refer to `Spec::changes`.
///
/// Each change replaces a mapping in its position. Thus the sequence of the
/// mappings, and the rule "the lowest byte wins", do not change.
fn apply_changes(mappings: &mut Vec<Mapping>, variant: &str, changes: &[(u8, Option<char>)]) {
    for (byte, old) in changes {
        let i = mappings
            .iter()
            .position(|m| m.code == [*byte])
            .unwrap_or_else(|| panic!("{variant}: byte {byte:#04X} has no mapping to change"));
        match old {
            Some(c) => {
                assert_ne!(mappings[i].text, c.to_string(), "{variant}: no change");
                mappings[i].text = c.to_string();
                mappings[i].directional = false;
            }
            None => {
                mappings.remove(i);
            }
        }
    }
}

/// The data from `UnicodeData.txt` that the tool uses.
struct Ucd {
    /// The canonical combining class of each code point that has one.
    ccc: BTreeMap<char, u8>,
    /// The canonical decomposition mapping of each code point that has one.
    /// A compatibility decomposition starts with a `<tag>`. This map does
    /// not include them.
    decomposition: BTreeMap<char, Vec<char>>,
    /// The general category of each code point that has its own line.
    category: BTreeMap<u32, String>,
    /// The ranges that the file gives with a `First` line and a `Last` line,
    /// for example the CJK ideographs, and the category of each range.
    ranges: Vec<(u32, u32, String)>,
}

impl Ucd {
    fn load(path: &Path) -> Ucd {
        let source = std::fs::read_to_string(path).unwrap_or_else(|e| {
            panic!(
                "cannot read {}: {e}\nDo ./scripts/fetch-sources.sh first.",
                path.display()
            )
        });
        let mut ccc = BTreeMap::new();
        let mut decomposition = BTreeMap::new();
        let mut category = BTreeMap::new();
        let mut ranges = Vec::new();
        let mut first = None;
        for line in source.lines() {
            let fields: Vec<&str> = line.split(';').collect();
            let value = u32::from_str_radix(fields[0], 16).unwrap();
            let general = fields[2].to_string();
            if fields[1].ends_with(", First>") {
                first = Some(value);
            } else if fields[1].ends_with(", Last>") {
                let start = first
                    .take()
                    .expect("a Last line comes after its First line");
                ranges.push((start, value, general));
            } else {
                category.insert(value, general);
            }
            let c = char::from_u32(value);
            // The surrogates are not scalars. They have no decomposition.
            let Some(c) = c else { continue };
            let class: u8 = fields[3].parse().unwrap();
            if class != 0 {
                ccc.insert(c, class);
            }
            if !fields[5].is_empty() && !fields[5].starts_with('<') {
                let parts = fields[5]
                    .split(' ')
                    .map(|h| char::from_u32(u32::from_str_radix(h, 16).unwrap()).unwrap())
                    .collect();
                decomposition.insert(c, parts);
            }
        }
        Ucd {
            ccc,
            decomposition,
            category,
            ranges,
        }
    }

    /// Gives the general category of `c`. A code point that the file does
    /// not give is `Cn`, unassigned.
    fn category(&self, c: char) -> &str {
        let value = u32::from(c);
        if let Some(general) = self.category.get(&value) {
            return general;
        }
        self.ranges
            .iter()
            .find(|(start, end, _)| (*start..=*end).contains(&value))
            .map_or("Cn", |(_, _, general)| general)
    }

    /// Tells you if `c` has no visible form alone. These characters are
    /// the control characters, the format characters, the combining marks
    /// that have no width, the separators other than U+0020, the private
    /// use characters, and the unassigned code points.
    fn is_hidden(&self, c: char) -> bool {
        match self.category(c) {
            "Cc" | "Cf" | "Co" | "Cn" | "Mn" | "Me" | "Zl" | "Zp" => true,
            "Zs" => c != ' ',
            _ => false,
        }
    }

    fn class(&self, c: char) -> u8 {
        self.ccc.get(&c).copied().unwrap_or(0)
    }

    /// Puts the combining marks in the canonical sequence: a stable sort of
    /// each run of marks by their class. Section 3.11 of The Unicode
    /// Standard gives this rule.
    fn reorder(&self, chars: &mut [char]) {
        for end in (1..chars.len()).rev() {
            for i in 0..end {
                let (a, b) = (self.class(chars[i]), self.class(chars[i + 1]));
                if a > b && b != 0 {
                    chars.swap(i, i + 1);
                }
            }
        }
    }

    /// The full canonical decomposition (NFD) of a text.
    fn nfd(&self, text: &str) -> String {
        fn push(ucd: &Ucd, c: char, out: &mut Vec<char>) {
            match ucd.decomposition.get(&c) {
                Some(parts) => parts.iter().for_each(|p| push(ucd, *p, out)),
                None => out.push(c),
            }
        }
        let mut out = Vec::new();
        text.chars().for_each(|c| push(self, c, &mut out));
        self.reorder(&mut out);
        out.into_iter().collect()
    }

    /// The decomposition of one step of a text: the function replaces each
    /// code point with its decomposition mapping one time.
    fn one_step(&self, text: &str) -> String {
        let mut out: Vec<char> = text
            .chars()
            .flat_map(|c| match self.decomposition.get(&c) {
                Some(parts) => parts.clone(),
                None => vec![c],
            })
            .collect();
        self.reorder(&mut out);
        out.into_iter().collect()
    }
}

/// Tells you if the encoder can encode `text` with the mappings in `enc`.
/// The encoder takes the longest mapping at each position.
fn can_encode(enc: &BTreeMap<String, u16>, text: &str) -> bool {
    let mut rest = text;
    while !rest.is_empty() {
        let longest = rest
            .char_indices()
            .map(|(i, c)| i + c.len_utf8())
            .filter(|end| enc.contains_key(&rest[..*end]))
            .max();
        match longest {
            Some(end) => rest = &rest[end..],
            None => return false,
        }
    }
    true
}

/// Gives the decomposed forms of the mappings in `enc` that the encoder
/// cannot encode with the mappings of the file. Refer to "Decomposed text"
/// at the top of this file.
///
/// If two mappings have the same decomposition, the lowest code wins. The
/// mappings are in text sequence, not in code sequence. Thus the function
/// compares the codes.
fn equivalent_forms(ucd: &Ucd, enc: &BTreeMap<String, u16>) -> BTreeMap<String, u16> {
    let mut added: BTreeMap<String, u16> = BTreeMap::new();
    for (text, code) in enc {
        let mut chars = text.chars();
        let singleton = match (chars.next(), chars.next()) {
            (Some(c), None) => ucd.decomposition.get(&c).is_some_and(|d| d.len() == 1),
            _ => false,
        };
        if singleton {
            continue;
        }
        for form in [ucd.one_step(text), ucd.nfd(text)] {
            if form.chars().count() < 2 || enc.contains_key(&form) || can_encode(enc, &form) {
                continue;
            }
            let entry = added.entry(form).or_insert(*code);
            *entry = (*entry).min(*code);
        }
    }
    added
}
