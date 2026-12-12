//! Tests for [`Decoder`] and [`Encoder`], with random input.
//!
//! A small random number generator makes the input. It has a fixed start
//! value. Thus each run examines the same input, and a failure always occurs
//! again. The crate has no dependencies. Thus these tests do not use a
//! property-test crate.
//!
//! The main condition: if the input comes in parts, the result is the same
//! as the result for all the input at one time. This is true for each
//! position of each division into parts.

mod common;

use common::{replacement_byte, Random};
use mac_encoding::{Decoder, Encoder, Encoding};

/// Gives random bytes. Half of them are lead bytes or high bytes. Thus the
/// input has many two-byte codes and many errors.
fn random_bytes(random: &mut Random, len: usize) -> Vec<u8> {
    (0..len)
        .map(|_| match random.below(4) {
            0 => random.below(0x80) as u8,
            1 => 0x41 + random.below(0x3E) as u8,
            _ => 0x80 + random.below(0x80) as u8,
        })
        .collect()
}

/// Gives random text. Most of it comes from bytes that decode. The other
/// characters are the ends of sequences, combining marks and Hangul jamo
/// that can make a decomposed form, and characters that have no code.
fn random_text(random: &mut Random, encoding: Encoding, len: usize) -> String {
    const EXTRA: [char; 14] = [
        '\u{20DE}',
        '\u{F87F}',
        '\u{F87E}',
        '\u{F860}',
        '0',
        '\u{1F600}',
        'e',
        '\u{0301}',
        '\u{0308}',
        '\u{3099}',
        '\u{1100}',
        '\u{1161}',
        '\u{11A8}',
        '\u{AC00}',
    ];
    let mut text = String::new();
    while text.chars().count() < len {
        if random.below(5) == 0 {
            text.push(EXTRA[random.below(EXTRA.len())]);
        } else {
            let bytes = random_bytes(random, 2);
            text.extend(encoding.decode(&bytes).chars().filter(|c| *c != '\u{FFFD}'));
        }
    }
    text
}

/// Divides `len` at random positions. Gives the ends of the parts.
fn random_cuts(random: &mut Random, len: usize) -> Vec<usize> {
    let mut cuts: Vec<usize> = (0..random.below(5))
        .map(|_| random.below(len + 1))
        .collect();
    cuts.push(len);
    cuts.sort_unstable();
    cuts
}

fn decode_in_parts(encoding: Encoding, bytes: &[u8], cuts: &[usize]) -> String {
    let mut decoder = Decoder::new(encoding);
    let mut out = String::new();
    let mut start = 0;
    for (n, end) in cuts.iter().enumerate() {
        out += &decoder.decode(&bytes[start..*end], n + 1 == cuts.len());
        start = *end;
    }
    assert!(!decoder.is_waiting());
    out
}

fn decode_strict_in_parts(
    encoding: Encoding,
    bytes: &[u8],
    cuts: &[usize],
) -> Result<String, mac_encoding::DecodeError> {
    let mut decoder = Decoder::new(encoding);
    let mut out = String::new();
    let mut start = 0;
    for (n, end) in cuts.iter().enumerate() {
        out += &decoder.decode_strict(&bytes[start..*end], n + 1 == cuts.len())?;
        start = *end;
    }
    Ok(out)
}

/// Gives the parts of `text`. A cut that is not on a character boundary
/// moves to the next boundary.
fn text_parts<'a>(text: &'a str, cuts: &[usize]) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for cut in cuts {
        let mut end = (*cut).max(start);
        while !text.is_char_boundary(end) {
            end += 1;
        }
        parts.push(&text[start..end]);
        start = end;
    }
    parts
}

fn encode_in_parts(
    encoding: Encoding,
    parts: &[&str],
) -> Result<Vec<u8>, mac_encoding::EncodeError> {
    let mut encoder = Encoder::new(encoding);
    let mut out = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        out.extend(encoder.encode(part, n + 1 == parts.len())?);
    }
    assert!(!encoder.is_waiting());
    Ok(out)
}

fn encode_html_in_parts(encoding: Encoding, parts: &[&str]) -> Vec<u8> {
    let mut encoder = Encoder::new(encoding);
    let mut out = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        out.extend(encoder.encode_html(part, n + 1 == parts.len()));
    }
    out
}

fn encode_with_replacement_in_parts(encoding: Encoding, parts: &[&str]) -> Vec<u8> {
    let mut encoder = Encoder::new(encoding);
    let mut out = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        out.extend(encoder.encode_with_replacement(
            part,
            n + 1 == parts.len(),
            replacement_byte(encoding),
        ));
    }
    out
}

#[test]
fn decoding_in_parts_gives_the_same_result() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for encoding in mac_encoding::ALL.iter().copied() {
        for _ in 0..300 {
            let len = random.below(40);
            let bytes = random_bytes(&mut random, len);
            let cuts = random_cuts(&mut random, bytes.len());
            assert_eq!(
                decode_in_parts(encoding, &bytes, &cuts),
                encoding.decode(&bytes),
                "{encoding}: {bytes:02X?} in parts {cuts:?}"
            );
            assert_eq!(
                decode_strict_in_parts(encoding, &bytes, &cuts),
                encoding.decode_strict(&bytes),
                "{encoding}: {bytes:02X?} in parts {cuts:?}"
            );
        }
    }
}

#[test]
fn decoding_one_byte_at_a_time_gives_the_same_result() {
    let mut random = Random(0x0123_4567_89AB_CDEF);
    for encoding in mac_encoding::ALL.iter().copied() {
        for _ in 0..50 {
            let bytes = random_bytes(&mut random, 30);
            let cuts: Vec<usize> = (1..=bytes.len()).collect();
            assert_eq!(
                decode_in_parts(encoding, &bytes, &cuts),
                encoding.decode(&bytes),
                "{encoding}: {bytes:02X?}"
            );
        }
    }
}

#[test]
fn encoding_in_parts_gives_the_same_result() {
    let mut random = Random(0xDEAD_BEEF_CAFE_F00D);
    for encoding in mac_encoding::ALL.iter().copied() {
        for _ in 0..300 {
            let len = random.below(20);
            let text = random_text(&mut random, encoding, len);
            let cuts = random_cuts(&mut random, text.len());
            let parts = text_parts(&text, &cuts);
            assert_eq!(
                encode_in_parts(encoding, &parts),
                encoding.encode(&text),
                "{encoding}: {text:?} in parts {parts:?}"
            );
            assert_eq!(
                encode_html_in_parts(encoding, &parts),
                encoding.encode_html(&text),
                "{encoding}: {text:?} in parts {parts:?}"
            );
            assert_eq!(
                encode_with_replacement_in_parts(encoding, &parts),
                encoding.encode_with_replacement(&text, replacement_byte(encoding)),
                "{encoding}: {text:?} in parts {parts:?}"
            );
        }
    }
}

#[test]
fn encoding_one_character_at_a_time_gives_the_same_result() {
    let mut random = Random(0x5555_AAAA_3333_CCCC);
    for encoding in mac_encoding::ALL.iter().copied() {
        for _ in 0..50 {
            let text = random_text(&mut random, encoding, 20);
            let parts: Vec<String> = text.chars().map(String::from).collect();
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
            assert_eq!(
                encode_html_in_parts(encoding, &parts),
                encoding.encode_html(&text),
                "{encoding}: {text:?}"
            );
            assert_eq!(
                encode_with_replacement_in_parts(encoding, &parts),
                encoding.encode_with_replacement(&text, replacement_byte(encoding)),
                "{encoding}: {text:?}"
            );
        }
    }
}

#[test]
fn random_bytes_obey_the_decoder_conditions() {
    // The decoder never fails in the "replacement" mode. If the "fatal" mode
    // gives a result, the two modes agree. Decoded text with no U+FFFD
    // encodes and decodes to the same text.
    let mut random = Random(0x1357_9BDF_0246_8ACE);
    for encoding in mac_encoding::ALL.iter().copied() {
        for _ in 0..500 {
            let len = random.below(60);
            let bytes = random_bytes(&mut random, len);
            let text = encoding.decode(&bytes);
            match encoding.decode_strict(&bytes) {
                Ok(strict) => assert_eq!(strict, text, "{encoding}: {bytes:02X?}"),
                Err(error) => {
                    assert!(text.contains('\u{FFFD}'), "{encoding}: {bytes:02X?}");
                    assert!(matches!(error.len, 1 | 2));
                    assert_eq!(bytes[error.index], error.byte);
                }
            }
            if !text.contains('\u{FFFD}') {
                let again = encoding.encode(&text).unwrap();
                assert_eq!(encoding.decode(&again), text, "{encoding}: {bytes:02X?}");
            }
        }
    }
}

#[test]
fn errors_count_from_the_start_of_the_stream() {
    let mut decoder = Encoding::Symbol.new_decoder();
    assert_eq!(
        decoder.decode_strict(b"ab", false).unwrap(),
        "\u{3B1}\u{3B2}"
    );
    // Mac OS Symbol has no mapping for byte 0x80.
    let error = decoder.decode_strict(b"c\x80", true).unwrap_err();
    assert_eq!((error.byte, error.index, error.len), (0x80, 3, 1));

    let mut encoder = Encoding::Roman.new_encoder();
    assert_eq!(encoder.encode("π", false).unwrap(), [0xB9]);
    let error = encoder.encode("a→", true).unwrap_err();
    assert_eq!((error.code_point, error.index), ('→', 3));
}

#[test]
fn a_decoder_is_ready_for_a_new_stream_after_the_last_part() {
    let mut decoder = Encoding::Roman.new_decoder();
    assert_eq!(decoder.decode(b"ab", true), "ab");
    assert_eq!(decoder.decode_strict(b"cd", true).unwrap(), "cd");
    assert_eq!(decoder.encoding(), Encoding::Roman);
}

#[cfg(feature = "cjk")]
#[test]
fn a_stream_that_stops_after_a_lead_byte_gives_an_error_at_the_end() {
    let mut decoder = Encoding::Japanese.new_decoder();
    assert_eq!(decoder.decode_strict(b"A\x88", false).unwrap(), "A");
    assert!(decoder.is_waiting());
    let error = decoder.decode_strict(b"", true).unwrap_err();
    assert_eq!((error.byte, error.index, error.len), (0x88, 1, 1));
    assert!(!decoder.is_waiting());
}
