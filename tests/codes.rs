//! Tests for [`Encoding::codes`], [`Encoding::floor_code_boundary`], and the
//! Pascal strings.

mod common;

use common::Random;
use mac_encoding::{Encoding, PascalError};

fn random_bytes(random: &mut Random, len: usize) -> Vec<u8> {
    (0..len)
        .map(|_| match random.below(3) {
            0 => random.below(0x80) as u8,
            _ => 0x80 + random.below(0x80) as u8,
        })
        .collect()
}

#[test]
fn the_codes_join_to_the_bytes_and_decode_as_the_bytes() {
    let mut random = Random(0x1357_9BDF_2468_ACE0);
    for encoding in mac_encoding::ALL.iter().copied() {
        for _ in 0..300 {
            let len = random.below(30);
            let bytes = random_bytes(&mut random, len);
            let codes: Vec<&[u8]> = encoding.codes(&bytes).collect();
            assert_eq!(codes.concat(), bytes, "{encoding}");
            let text: String = codes.iter().map(|code| encoding.decode(code)).collect();
            assert_eq!(text, encoding.decode(&bytes), "{encoding}: {bytes:02X?}");
            assert!(codes.iter().all(|code| (1..=2).contains(&code.len())));
        }
    }
}

#[test]
fn the_encoder_writes_no_code_that_joins_with_the_byte_before_it() {
    // In Mac OS Devanagari, Gujarati, and Gurmukhi, some bytes decode alone
    // and also start a two-byte code. The test finds each such pair with the
    // decoder. The text of the two bytes, one after the other, must encode
    // to bytes that decode to the same text, or give an error. The same
    // applies if the text comes in two parts.
    let mut found = 0;
    for encoding in mac_encoding::ALL.iter().copied() {
        let alone: Vec<(u8, String)> = (0..=255u8)
            .filter_map(|byte| {
                encoding
                    .decode_strict(&[byte])
                    .ok()
                    .map(|text| (byte, text))
            })
            .collect();
        for (before, first) in &alone {
            for (byte, second) in &alone {
                if encoding.codes(&[*before, *byte]).count() != 1 {
                    continue;
                }
                found += 1;
                let text = format!("{first}{second}");
                if let Ok(bytes) = encoding.encode(&text) {
                    assert_eq!(encoding.decode(&bytes), text, "{encoding}: {text:?}");
                }
                let mut encoder = encoding.new_encoder();
                let first_part = encoder.encode(first, false);
                let second_part = encoder.encode(second, true);
                if let (Ok(mut bytes), Ok(rest)) = (first_part, second_part) {
                    bytes.extend(rest);
                    assert_eq!(encoding.decode(&bytes), text, "{encoding}: {text:?}");
                }
            }
        }
    }
    assert!(found > 10, "found only {found} pairs");

    // VIRAMA and then NUKTA. `0xE8 0xE9` is VIRAMA and ZERO WIDTH JOINER.
    let error = Encoding::Devanagari.encode("\u{094D}\u{093C}").unwrap_err();
    assert_eq!((error.code_point, error.index), ('\u{093C}', 3));
    assert_eq!(
        Encoding::Devanagari.encode_html("\u{094D}\u{093C}"),
        b"\xE8&#2364;"
    );
}

#[test]
fn a_single_byte_encoding_has_one_byte_codes() {
    let bytes: Vec<u8> = (0..=255).collect();
    for encoding in [Encoding::Roman, Encoding::Cyrillic, Encoding::Symbol] {
        assert_eq!(encoding.codes(&bytes).count(), 256);
    }
}

#[cfg(feature = "cjk")]
#[test]
fn a_trail_byte_is_not_a_code() {
    // ソ is 0x83 0x5C in Mac OS Japanese. 0x5C alone is ¥.
    let bytes = [0x83, 0x5C, 0x5C];
    let codes: Vec<&[u8]> = Encoding::Japanese.codes(&bytes).collect();
    assert_eq!(codes, [&[0x83, 0x5C][..], &[0x5C][..]]);
    // A lead byte at the end is one code, as the decoder gives one error.
    let codes: Vec<&[u8]> = Encoding::Japanese.codes(&[0x41, 0x83]).collect();
    assert_eq!(codes, [&[0x41][..], &[0x83][..]]);
}

#[test]
fn the_boundary_is_the_last_code_start_at_or_before_the_index() {
    let mut random = Random(0x0F0F_1E1E_2D2D_3C3C);
    for encoding in mac_encoding::ALL.iter().copied() {
        for _ in 0..100 {
            let len = random.below(30);
            let bytes = random_bytes(&mut random, len);
            let mut starts = vec![0];
            for code in encoding.codes(&bytes) {
                starts.push(starts.last().unwrap() + code.len());
            }
            for index in 0..=bytes.len() + 2 {
                let expected = *starts.iter().filter(|s| **s <= index).max().unwrap();
                assert_eq!(
                    encoding.floor_code_boundary(&bytes, index),
                    expected.min(bytes.len()),
                    "{encoding}: {bytes:02X?} at {index}"
                );
            }
        }
    }
}

#[cfg(feature = "cjk")]
#[test]
fn a_cut_at_the_boundary_keeps_whole_characters() {
    let japanese = Encoding::Japanese;
    let bytes = japanese.encode("A日本語").unwrap();
    assert_eq!(bytes.len(), 7);
    let cuts: Vec<usize> = (0..=7)
        .map(|i| japanese.floor_code_boundary(&bytes, i))
        .collect();
    assert_eq!(cuts, [0, 1, 1, 3, 3, 5, 5, 7]);
}

#[test]
fn a_pascal_string_goes_through_and_comes_back() {
    for text in ["", "CODE", "Résumé", "a name with 31 bytes in it....."] {
        let bytes = Encoding::Roman.encode_pascal(text, 31).unwrap();
        assert_eq!(usize::from(bytes[0]), bytes.len() - 1);
        let (back, rest) = Encoding::Roman.decode_pascal(&bytes).unwrap();
        assert_eq!(back, text);
        assert!(rest.is_empty());
    }
}

#[test]
fn a_pascal_string_gives_the_bytes_after_it() {
    let data = b"\x02ab\x03cde\x00";
    let (first, rest) = Encoding::Roman.decode_pascal(data).unwrap();
    let (second, rest) = Encoding::Roman.decode_pascal(rest).unwrap();
    let (third, rest) = Encoding::Roman.decode_pascal(rest).unwrap();
    assert_eq!(
        (first.as_str(), second.as_str(), third.as_str()),
        ("ab", "cde", "")
    );
    assert!(rest.is_empty());
    assert_eq!(Encoding::Roman.decode_pascal(rest), None);
    assert_eq!(Encoding::Roman.decode_pascal(b"\x03ab"), None);
}

#[test]
fn a_pascal_string_that_is_too_long_gives_an_error() {
    let long = "x".repeat(256);
    assert_eq!(
        Encoding::Roman.encode_pascal(&long, 255),
        Err(PascalError::TooLong { len: 256, max: 255 })
    );
    assert_eq!(
        Encoding::Roman.encode_pascal("abc", 2),
        Err(PascalError::TooLong { len: 3, max: 2 })
    );
    assert_eq!(Encoding::Roman.encode_pascal("ab", 2).unwrap(), b"\x02ab");
    assert!(matches!(
        Encoding::Roman.encode_pascal("→", 255),
        Err(PascalError::Encode(e)) if e.code_point == '→'
    ));
    let text = PascalError::TooLong { len: 40, max: 31 }.to_string();
    assert!(text.contains("40") && text.contains("31"), "{text}");
}
