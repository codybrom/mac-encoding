//! Tests for [`Encoding::encode_with_replacement`] and
//! [`Encoding::is_one_byte_code`].

mod common;

use common::replacement_byte;
use mac_encoding::Encoding;

#[test]
fn replacement_writes_the_byte_for_each_code_point_with_no_code() {
    let roman = Encoding::Roman;
    assert_eq!(roman.encode_with_replacement("café", b'?'), b"caf\x8E");
    assert_eq!(roman.encode_with_replacement("a→b", b'?'), b"a?b");
    assert_eq!(roman.encode_with_replacement("→→", b'_'), b"__");
    // A character outside the BMP is one code point, thus one byte.
    assert_eq!(roman.encode_with_replacement("a😀b", b'?'), b"a?b");
}

#[test]
fn a_replacement_byte_is_accepted_only_if_it_is_a_complete_code() {
    // A byte is a complete one-byte code if it decodes alone, if no
    // following byte joins with it, and if it joins with no byte before it
    // that decodes alone. The test finds these bytes with the decoder,
    // independently of `is_one_byte_code`. The predicate must give the same
    // answer, and the function must accept exactly these bytes.
    for encoding in mac_encoding::ALL.iter().copied() {
        let alone: Vec<u8> = (0..=255u8)
            .filter(|byte| encoding.decode_strict(&[*byte]).is_ok())
            .collect();
        for byte in 0..=255u8 {
            let complete = alone.contains(&byte)
                && (0..=255u8).all(|next| encoding.codes(&[byte, next]).count() == 2)
                && alone
                    .iter()
                    .all(|before| encoding.codes(&[*before, byte]).count() == 2);
            assert_eq!(
                encoding.is_one_byte_code(byte),
                complete,
                "{encoding}: {byte:#04X}"
            );
            let accepted =
                std::panic::catch_unwind(|| encoding.encode_with_replacement("\u{1F600}", byte));
            match accepted {
                Ok(bytes) => {
                    assert!(complete, "{encoding}: {byte:#04X} is not a code");
                    assert_eq!(bytes, [byte]);
                }
                Err(_) => assert!(!complete, "{encoding}: {byte:#04X} is a code"),
            }
        }
    }
}

#[test]
#[should_panic(expected = "the replacement byte 0xFF is not a one-byte code of Mac OS Thai")]
fn a_replacement_byte_with_no_character_panics() {
    Encoding::Thai.encode_with_replacement("a", 0xFF);
}

#[test]
#[should_panic(expected = "the replacement byte 0x3F is not a one-byte code of Mac OS Keyboard")]
fn the_encoder_also_checks_the_replacement_byte() {
    Encoding::Keyboard
        .new_encoder()
        .encode_with_replacement("a", false, b'?');
}

#[cfg(feature = "cjk")]
#[test]
#[should_panic(expected = "the replacement byte 0x88 is not a one-byte code of Mac OS Japanese")]
fn a_lead_byte_is_not_a_replacement_byte() {
    // Without the check, "a😀b" gives 61 88 62. The lead byte 0x88 joins
    // with the next byte if that byte is not ASCII.
    Encoding::Japanese.encode_with_replacement("a\u{1F600}b", 0x88);
}

#[test]
#[should_panic(expected = "the replacement byte 0xE9 is not a one-byte code of Mac OS Devanagari")]
fn a_byte_that_joins_with_the_byte_before_it_is_not_a_replacement_byte() {
    // Without the check, "्😀" gives E8 E9. The decoder reads these two
    // bytes as one code: VIRAMA and ZERO WIDTH JOINER.
    Encoding::Devanagari.encode_with_replacement("\u{094D}\u{1F600}", 0xE9);
}

#[test]
fn replacement_keeps_a_sequence_that_has_a_code() {
    // Some one-byte codes show a sequence of code points. The test finds
    // them in the tables. If the encoder replaces each code point of the
    // sequence, the result is different.
    let mut found = 0;
    for encoding in mac_encoding::ALL.iter().copied() {
        for byte in 0..=255u8 {
            let text = encoding.decode(&[byte]);
            if text.chars().count() > 1 && text.chars().all(|c| c != '\u{FFFD}') {
                assert_eq!(
                    encoding.encode_with_replacement(&text, replacement_byte(encoding)),
                    encoding.encode(&text).unwrap(),
                    "{encoding}: {text:?}"
                );
                found += 1;
            }
        }
    }
    assert!(found > 20, "found only {found} sequences");
}
