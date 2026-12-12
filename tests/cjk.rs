//! Tests for the four CJK encodings: Japanese, Chinese Simplified, Chinese
//! Traditional, and Korean.
//!
//! `tests/apple_conformance.rs` compares each mapping with Apple's file.
//! These tests examine the conditions that are not lines in the files: the
//! lead bytes, the errors, and the user-defined range of Mac OS Japanese.
//! They examine the tables only. Thus they run without the directory
//! `data/`. They run only with the feature `cjk`.

#![cfg(feature = "cjk")]

use mac_encoding::Encoding;

const CJK: [Encoding; 4] = [
    Encoding::ChineseSimplified,
    Encoding::ChineseTraditional,
    Encoding::Japanese,
    Encoding::Korean,
];

#[test]
fn ideograph_one_and_hangul_ga() {
    // Each code is from the standard that the encoding extends: Shift-JIS,
    // GB 2312 (EUC-CN), Big5, and KS X 1001 (EUC-KR).
    let cases: [(Encoding, [u8; 2], &str); 4] = [
        (Encoding::Japanese, [0x88, 0xEA], "\u{4E00}"),
        (Encoding::ChineseSimplified, [0xD2, 0xBB], "\u{4E00}"),
        (Encoding::ChineseTraditional, [0xA4, 0x40], "\u{4E00}"),
        (Encoding::Korean, [0xB0, 0xA1], "\u{AC00}"),
    ];
    for (encoding, code, text) in cases {
        assert_eq!(encoding.decode(&code), text, "{encoding}");
        assert_eq!(encoding.encode(text).unwrap(), code, "{encoding}");
    }
}

#[test]
fn ascii_text_and_cjk_text_go_together() {
    let text = "CODE \u{4E00} CODE";
    let bytes = Encoding::ChineseTraditional.encode(text).unwrap();
    assert_eq!(bytes, b"CODE \xA4\x40 CODE");
    assert_eq!(Encoding::ChineseTraditional.decode(&bytes), text);
}

#[test]
fn a_lead_byte_at_the_end_is_an_error() {
    for encoding in CJK {
        let lead = (0x80..=0xFFu8)
            .find(|b| {
                encoding.decode_strict(&[*b, 0xA1]).is_ok() && encoding.decode(&[*b]) == "\u{FFFD}"
            })
            .unwrap_or_else(|| panic!("{encoding} has no lead byte"));
        assert_eq!(encoding.decode(&[b'A', lead]), "A\u{FFFD}", "{encoding}");
        let error = encoding.decode_strict(&[b'A', lead]).unwrap_err();
        assert_eq!(error.encoding, encoding);
        assert_eq!(
            (error.byte, error.index, error.len),
            (lead, 1, 1),
            "{encoding}"
        );
    }
}

#[test]
fn an_ascii_byte_after_a_lead_byte_is_read_again() {
    // In the Shift_JIS, Big5, and EUC-KR decoders of the standard, an ASCII
    // byte that does not complete a code is read again. Thus one bad byte
    // does not remove the next character.
    //
    // In Mac OS Japanese, 0x8120 is not a code, because 0x20 is not a trail
    // byte.
    assert_eq!(Encoding::Japanese.decode(&[0x81, 0x20, 0x41]), "\u{FFFD} A");
    let error = Encoding::Japanese.decode_strict(&[0x81, 0x20]).unwrap_err();
    assert_eq!((error.byte, error.index, error.len), (0x81, 0, 1));
    // In Mac OS Korean, 0xA120 is not a code.
    assert_eq!(Encoding::Korean.decode(&[0xA1, 0x20]), "\u{FFFD} ");
}

#[test]
fn a_non_ascii_byte_after_a_lead_byte_is_part_of_the_error() {
    // In the decoders of the standard, a byte that is not ASCII and does
    // not complete a code is part of the error. Thus the decoder gives one
    // replacement character for the two bytes.
    //
    // In Mac OS Japanese, byte 0xFD alone is COPYRIGHT SIGN. But 0x81FD is
    // not a code.
    assert_eq!(Encoding::Japanese.decode(&[0xFD]), "\u{00A9}");
    assert_eq!(Encoding::Japanese.decode(&[0x81, 0xFD, 0x41]), "\u{FFFD}A");
    let error = Encoding::Japanese
        .decode_strict(&[0x41, 0x81, 0xFD])
        .unwrap_err();
    assert_eq!((error.byte, error.index, error.len), (0x81, 1, 2));
    assert_eq!(
        error.to_string(),
        "Mac OS Japanese has no character for the 2 bytes that start with byte 0x81 at index 1"
    );
    // In Mac OS Korean, byte 0x80 alone is NO-BREAK SPACE. But 0xA180 is not
    // a code.
    assert_eq!(Encoding::Korean.decode(&[0x80]), "\u{00A0}");
    assert_eq!(Encoding::Korean.decode(&[0xA1, 0x80]), "\u{FFFD}");
}

#[test]
fn a_lead_byte_with_no_codes_takes_its_trail_byte() {
    // In Mac OS Japanese, 0xEE and 0xEF are lead bytes, but Apple gives no
    // code that starts with them. The code has two bytes all the same. Thus
    // the trail byte does not become a separate character.
    assert_eq!(Encoding::Japanese.decode(&[0xEE, 0x9F, 0x41]), "\u{FFFD}A");
    assert_eq!(Encoding::Japanese.decode(&[0xEF, 0x41]), "\u{FFFD}A");
}

#[test]
fn a_byte_that_is_not_a_lead_byte_is_an_error_alone() {
    // In Mac OS Korean, byte 0xA0 has no mapping and is not a lead byte.
    assert_eq!(
        Encoding::Korean.decode(&[0xA0, 0xB0, 0xA1]),
        "\u{FFFD}\u{AC00}"
    );
}

#[test]
fn the_japanese_user_defined_range_is_private_use() {
    // JAPANESE.TXT does not list these codes. Its note "Mapping the
    // user-defined range" gives the rule: 0xF040 to 0xFCFC map to U+E000 to
    // U+E98B in sequence. Each lead byte has the trail bytes 0x40 to 0x7E
    // and 0x80 to 0xFC. This test calculates the rule again, independently
    // of the generator.
    let mut value = 0xE000u32;
    for lead in 0xF0..=0xFCu8 {
        for trail in (0x40..=0x7Eu8).chain(0x80..=0xFC) {
            let text = char::from_u32(value).unwrap().to_string();
            assert_eq!(
                Encoding::Japanese.decode(&[lead, trail]),
                text,
                "{lead:02X}{trail:02X}"
            );
            assert_eq!(Encoding::Japanese.encode(&text).unwrap(), [lead, trail]);
            value += 1;
        }
    }
    assert_eq!(value - 1, 0xE98B);
    assert!(Encoding::Japanese.encode("\u{E98C}").is_err());
}

#[test]
fn backslash_and_yen_in_japanese() {
    // Byte 0x5C is YEN SIGN. Apple added REVERSE SOLIDUS at byte 0x80. Thus
    // a path with backslashes encodes to 0x80 and not to 0x5C.
    assert_eq!(Encoding::Japanese.decode(&[0x5C, 0x80]), "\u{00A5}\\");
    assert_eq!(Encoding::Japanese.encode("\\").unwrap(), [0x80]);
    assert_eq!(Encoding::Japanese.encode("\u{00A5}").unwrap(), [0x5C]);
}

#[test]
fn a_korean_code_can_give_a_sequence() {
    // Unicode has no single character for a digit in a square. Apple gives
    // the digit and COMBINING ENCLOSING SQUARE. The encoder must find the
    // sequence, and a digit alone must stay one byte.
    assert_eq!(Encoding::Korean.decode(&[0xA5, 0x41]), "0\u{20DE}");
    assert_eq!(Encoding::Korean.encode("0\u{20DE}").unwrap(), [0xA5, 0x41]);
    assert_eq!(Encoding::Korean.encode("0").unwrap(), [0x30]);
    assert_eq!(
        Encoding::Korean.encode("10\u{20DE}").unwrap(),
        [0x31, 0xA5, 0x41]
    );
}

#[test]
fn ascii_text_is_never_part_of_a_sequence() {
    // A mapping with more than one code point always has a character that
    // is not ASCII. Thus ASCII text encodes one byte for each character in
    // each encoding that keeps ASCII. This test examines all pairs.
    for encoding in mac_encoding::ALL.iter().copied() {
        let keeps_ascii = (0x20..=0x7Eu8).all(|b| encoding.decode(&[b]) == (b as char).to_string());
        if !keeps_ascii {
            continue;
        }
        for a in 0x20..=0x7Eu8 {
            for b in 0x20..=0x7Eu8 {
                let text = [a, b];
                let text = core::str::from_utf8(&text).unwrap();
                assert_eq!(encoding.encode(text).unwrap(), [a, b], "{encoding}");
            }
        }
    }
}

#[test]
fn cjk_identifiers() {
    assert_eq!(
        Encoding::from_id("chinese-simplified"),
        Some(Encoding::ChineseSimplified)
    );
    assert_eq!(
        Encoding::from_id("chinese-traditional"),
        Some(Encoding::ChineseTraditional)
    );
    assert_eq!(Encoding::from_id("japanese"), Some(Encoding::Japanese));
    assert_eq!(Encoding::from_id("korean"), Some(Encoding::Korean));
    for encoding in CJK {
        // The standard does not have these encodings. Its `Shift_JIS`,
        // `GBK`, `Big5`, and `EUC-KR` are different mappings.
        assert_eq!(encoding.whatwg_name(), None);
        assert!(encoding.labels().is_empty());
        assert!(!encoding.decode_is_lossy());
        assert!(!encoding.is_directional());
    }
}
